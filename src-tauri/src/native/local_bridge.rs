//! Native Local REST & Event Bridge
//!
//! Provides a local HTTP server on 127.0.0.1:32123 for external CLI, scripts,
//! and webhook integrations to interact with Dex directly.

use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use serde_json::{json, Value};
use crate::engine::ExecutionRuntime;
use crate::engine::runtime::MAX_GOAL_CHARS;

pub struct LocalBridgeServer {
    port: u16,
    runtime: Arc<ExecutionRuntime>,
}

fn token_file_path(file_name: &str) -> Option<std::path::PathBuf> {
    dirs::data_dir().map(|d| d.join("Dex").join(file_name))
}

fn new_token_value() -> String {
    format!("dex_{}", uuid::Uuid::new_v4().to_string().replace('-', ""))
}

/// Read a token file only if its contents match the exact generated format
/// (dex_ + 32 hex chars, from a UUID). A planted/invalid file is ignored,
/// never adopted.
fn read_valid_token(path: &std::path::Path) -> Option<String> {
    let tok = std::fs::read_to_string(path).ok()?;
    let trimmed = tok.trim().to_string();
    let valid_format = trimmed.len() == 36
        && trimmed.starts_with("dex_")
        && trimmed[4..].chars().all(|c| c.is_ascii_hexdigit());
    valid_format.then_some(trimmed)
}

/// Create the full bridge token atomically.
///
/// A second Dex instance starting concurrently must not create a different
/// token and race the first one to the file: the loser would then serve a
/// token that clients cannot read from disk. `create_new` makes exactly one
/// creator win; the loser re-reads the winner's file.
fn get_or_create_bridge_token() -> String {
    if let Some(path) = token_file_path("bridge.token") {
        if let Some(tok) = read_valid_token(&path) {
            return tok;
        }
        let new_token = new_token_value();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                use std::io::Write;
                if f.write_all(new_token.as_bytes()).is_ok() {
                    let _ = f.sync_all();
                    return new_token;
                }
                // Write failed after the file was created: fall through to
                // the replace path so a valid token still ends up on disk.
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // Another instance won the race — adopt its token.
                if let Some(tok) = read_valid_token(&path) {
                    return tok;
                }
            }
            Err(_) => {}
        }
        // The file exists but holds an invalid value (planted/corrupt) or a
        // concurrent creator wrote a partial value: replace it atomically.
        if write_token_atomic(&path, &new_token).is_ok() {
            return new_token;
        }
        // Could not persist: fall back to an ephemeral token. It is still
        // valid for this session (clients can fetch it from the IPC status
        // surface), but it is not shared across restarts.
        log::warn!(
            target: "bridge",
            "failed to persist bridge.token; using an ephemeral in-memory token"
        );
        return new_token;
    }
    new_token_value()
}

/// Write a token file atomically (temp file + rename) so a crash mid-write
/// can never leave a half-written (and therefore invalid) token behind.
fn write_token_atomic(path: &std::path::Path, token: &str) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp",
        path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "token".to_string())
    ));
    std::fs::write(&tmp, token)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Authorization scope of a bridge token. The full token (bridge.token)
/// satisfies every scope — existing clients keep working unchanged. Scoped
/// tokens are least-privilege credentials for narrower integrations:
///
/// * `Goal` — POST /api/goal only. Executions still pass through the
///   in-app autonomy policy and step approvals, but the holder cannot raw
///   click/type/hotkey around them.
/// * `Read` — GET /api/status only (health is unauthenticated for all).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeScope {
    Full,
    Goal,
    Read,
}

impl BridgeScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Goal => "goal",
            Self::Read => "read",
        }
    }

    /// Parse a user-supplied scope name (IPC). Only the mintable scoped
    /// variants are accepted — "full" is never generated over IPC; the
    /// full token is created at startup in bridge.token as before.
    pub fn parse_scoped(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "goal" => Ok(Self::Goal),
            "read" => Ok(Self::Read),
            other => Err(format!(
                "Unknown bridge token scope '{other}'; use 'goal' or 'read'"
            )),
        }
    }

    fn permits(self, required: Self) -> bool {
        self == Self::Full || self == required
    }
}

/// Scope a route requires. Everything not explicitly narrower needs Full:
/// screenshots are sensitive reads, and click/type/hotkey/cursor/rect/app
/// are direct actuation outside the autonomy policy.
fn required_scope(method: &str, path: &str) -> BridgeScope {
    match (method, path) {
        ("GET", "/api/status")
        | ("GET", "/api/dictation/history")
        | ("GET", "/api/meetings")
        | ("GET", "/api/capture/history") => BridgeScope::Read,
        ("POST", "/api/goal") => BridgeScope::Goal,
        _ => BridgeScope::Full,
    }
}

/// Maximum concurrent bridge connections. The accept loop spawns a task
/// per connection (each can buffer up to the 512KB request cap); without a
/// bound, any local process could exhaust memory/FDs with a flood of
/// slow-loris sockets that never complete a request.
const MAX_BRIDGE_CONNECTIONS: usize = 32;

/// Maximum request body size (512 KB).
const MAX_REQUEST_BYTES: usize = 512 * 1024;

/// Maximum response body size. The screenshot route returns a base64 JPEG,
/// which is by far the largest response; the cap keeps one authenticated
/// client from pushing unbounded data into a stalled socket.
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// Deadline for reading a request (headers + body).
const REQUEST_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Deadline for the header phase only. Unauthenticated clients are
/// rejected as soon as the headers arrive, so a slow-loris that never
/// sends them cannot hold a connection permit for the full body timeout.
const HEADER_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// Deadline for writing a response. Without it a client that stops reading
/// blocks the write forever and holds a connection permit.
const RESPONSE_WRITE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Maximum number of bridge screenshot captures in flight at once. Each
/// capture allocates a full-window bitmap plus its RGB copy, so concurrent
/// captures would otherwise multiply memory without bound.
const MAX_CONCURRENT_CAPTURES: usize = 2;

/// Semaphore limiting concurrent bridge screenshot captures.
fn bridge_capture_semaphore() -> &'static tokio::sync::Semaphore {
    static SEM: std::sync::OnceLock<tokio::sync::Semaphore> = std::sync::OnceLock::new();
    SEM.get_or_init(|| tokio::sync::Semaphore::new(MAX_CONCURRENT_CAPTURES))
}

/// Path of the HTTP request line (`GET /api/status HTTP/1.1` → `/api/status`).
fn request_line_path(header_block: &str) -> Option<&str> {
    let first = header_block.lines().next()?;
    let mut parts = first.split_whitespace();
    let _method = parts.next()?;
    parts.next()
}

/// True when the header block carries a bridge credential header.
fn headers_contain_auth(header_block: &str) -> bool {
    header_block.lines().any(|line| {
        let Some((k, _)) = line.split_once(':') else {
            return false;
        };
        let key = k.trim().to_ascii_lowercase();
        key == "authorization" || key == "x-dex-auth"
    })
}

/// Parse the declared body length from a raw header block.
///
/// Ambiguous framing is refused: duplicate `Content-Length` headers, an
/// unparsable value, or `Transfer-Encoding` all raise an error so the
/// request is rejected before any body byte is interpreted.
fn parse_content_length(headers: &str) -> Result<usize, &'static str> {
    let mut declared: Option<usize> = None;
    for line in headers.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        if key == "transfer-encoding" {
            return Err("Transfer-Encoding is not supported");
        }
        if key == "content-length" {
            if declared.is_some() {
                return Err("Duplicate Content-Length header");
            }
            let parsed = v
                .trim()
                .parse::<usize>()
                .map_err(|_| "Invalid Content-Length header")?;
            if parsed > MAX_REQUEST_BYTES {
                return Err("Payload exceeds 512KB limit");
            }
            declared = Some(parsed);
        }
    }
    Ok(declared.unwrap_or(0))
}

#[derive(Debug, Clone)]
pub struct BridgeTokens {
    pub full: String,
    pub goal: Option<String>,
    pub read: Option<String>,
}

impl BridgeTokens {
    fn load_from_disk() -> Self {
        let scoped = |file: &str| {
            token_file_path(file).and_then(|p| read_valid_token(&p))
        };
        Self {
            full: get_or_create_bridge_token(),
            goal: scoped("bridge.goal.token"),
            read: scoped("bridge.read.token"),
        }
    }

    /// Which scope a presented credential belongs to, if any. Full is
    /// checked first so a duplicated value keeps full access.
    fn authenticate(&self, provided: &str) -> Option<BridgeScope> {
        if secrets_equal(provided, &self.full) {
            return Some(BridgeScope::Full);
        }
        if let Some(goal) = &self.goal {
            if secrets_equal(provided, goal) {
                return Some(BridgeScope::Goal);
            }
        }
        if let Some(read) = &self.read {
            if secrets_equal(provided, read) {
                return Some(BridgeScope::Read);
            }
        }
        None
    }
}

static SHARED_BRIDGE_TOKENS: std::sync::OnceLock<std::sync::RwLock<BridgeTokens>> =
    std::sync::OnceLock::new();

/// Process-wide bridge token store, initialized from disk on first use and
/// kept in sync by generate/revoke so rotation/revocation apply immediately
/// without a restart.
pub fn shared_bridge_tokens() -> &'static std::sync::RwLock<BridgeTokens> {
    SHARED_BRIDGE_TOKENS.get_or_init(|| {
        std::sync::RwLock::new(BridgeTokens::load_from_disk())
    })
}

fn scoped_token_file(scope: BridgeScope) -> Option<&'static str> {
    match scope {
        BridgeScope::Goal => Some("bridge.goal.token"),
        BridgeScope::Read => Some("bridge.read.token"),
        BridgeScope::Full => None,
    }
}

/// Mint (or rotate) a scoped bridge token, persist it, and return the value
/// once for the caller to hand to the user. Generation overwrites any
/// previous scoped token of the same scope (the old value stops working
/// immediately).
///
/// File write and in-memory update happen under the same exclusive lock:
/// a concurrent revoke must not be able to interleave between them and
/// leave a token alive on disk while the memory says it is gone.
pub fn generate_scoped_bridge_token(scope: BridgeScope) -> Result<String, String> {
    let file = scoped_token_file(scope)
        .ok_or_else(|| "The full-access token is managed via bridge.token, not generated here".to_string())?;
    let path = token_file_path(file)
        .ok_or_else(|| "No data directory available to store the bridge token".to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create token directory: {e}"))?;
    }
    let token = new_token_value();

    let mut tokens = shared_bridge_tokens()
        .write()
        .map_err(|_| "Bridge token store lock poisoned".to_string())?;
    write_token_atomic(&path, &token).map_err(|e| format!("Failed to write bridge token: {e}"))?;

    match scope {
        BridgeScope::Goal => tokens.goal = Some(token.clone()),
        BridgeScope::Read => tokens.read = Some(token.clone()),
        BridgeScope::Full => unreachable!("rejected above"),
    }
    Ok(token)
}

/// Revoke a scoped bridge token (file + memory). Idempotent.
///
/// A failed deletion must not be reported as a successful revocation: the
/// file would be reloaded on the next start and the token would come back
/// to life. When the file cannot be removed it is truncated instead —
/// `read_valid_token` rejects anything that is not a well-formed token, so
/// the revoked value can never be adopted again.
pub fn revoke_scoped_bridge_token(scope: BridgeScope) -> Result<(), String> {
    let mut tokens = shared_bridge_tokens()
        .write()
        .map_err(|_| "Bridge token store lock poisoned".to_string())?;

    let mut durable_error: Option<String> = None;
    if let Some(file) = scoped_token_file(scope) {
        if let Some(path) = token_file_path(file) {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    // Deletion failed (read-only file, locked handle, ...).
                    // Invalidate the file content so it cannot be reloaded.
                    let invalidated = std::fs::write(&path, "")
                        .map_err(|e2| format!("Failed to remove bridge token ({e}) and failed to invalidate it ({e2})"));
                    if let Err(msg) = invalidated {
                        durable_error = Some(msg);
                    }
                }
            }
        }
    }
    match scope {
        BridgeScope::Goal => tokens.goal = None,
        BridgeScope::Read => tokens.read = None,
        BridgeScope::Full => {}
    }
    match durable_error {
        Some(msg) => Err(msg),
        None => Ok(()),
    }
}

/// Whether scoped tokens currently exist (values are never exposed here).
pub fn scoped_bridge_token_status() -> (bool, bool) {
    let tokens = shared_bridge_tokens()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    (tokens.goal.is_some(), tokens.read.is_some())
}

impl LocalBridgeServer {
    pub fn new(runtime: Arc<ExecutionRuntime>) -> Self {
        // Initialize (and create if needed) the full bridge token on disk.
        let _ = shared_bridge_tokens();
        Self {
            port: 32123,
            runtime,
        }
    }

    pub fn start(self) {
        std::thread::Builder::new()
            .name("dex-local-bridge".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        eprintln!("LocalBridgeServer: Failed to create tokio runtime: {}", e);
                        return;
                    }
                };

                rt.block_on(async move {
                    let addr = format!("127.0.0.1:{}", self.port);
                    let listener = match TcpListener::bind(&addr).await {
                        Ok(l) => l,
                        Err(e) => {
                            eprintln!("LocalBridgeServer: Failed to bind to {}: {}", addr, e);
                            return;
                        }
                    };

                    let conn_semaphore =
                        Arc::new(tokio::sync::Semaphore::new(MAX_BRIDGE_CONNECTIONS));

                    loop {
                        // Survive transient accept errors: previously the
                        // `while let Ok(...)` loop exited permanently on the
                        // first error and the bridge died silently.
                        let (mut socket, _) = match listener.accept().await {
                            Ok(pair) => pair,
                            Err(e) => {
                                log::warn!(target: "bridge", "accept error (continuing): {e}");
                                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                                continue;
                            }
                        };
                        // Connection cap: drop (close) sockets beyond the
                        // limit instead of spawning unbounded tasks.
                        let permit = match conn_semaphore.clone().try_acquire_owned() {
                            Ok(p) => p,
                            Err(_) => {
                                log::warn!(target: "bridge", "connection cap ({MAX_BRIDGE_CONNECTIONS}) reached; dropping connection");
                                continue;
                            }
                        };
                        let runtime = self.runtime.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            let mut req_bytes = Vec::new();
                            let mut temp_buf = [0u8; 4096];
                            let mut content_length: Option<usize> = None;
                            let mut header_len = 0usize;
                            let mut payload_too_large = false;
                            let mut framing_error: Option<&'static str> = None;
                            let mut read_deadline =
                                tokio::time::Instant::now() + HEADER_READ_TIMEOUT;

                            loop {
                                let read_fut = socket.read(&mut temp_buf);
                                let n = match tokio::time::timeout_at(read_deadline, read_fut).await {
                                    Ok(Ok(n)) if n > 0 => n,
                                    _ => break,
                                };
                                req_bytes.extend_from_slice(&temp_buf[..n]);

                                if content_length.is_none() && framing_error.is_none() {
                                    if let Some(pos) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                                        header_len = pos + 4;
                                        let headers_str = String::from_utf8_lossy(&req_bytes[..pos]);
                                        // Reject unauthenticated requests as
                                        // soon as the headers are in: a
                                        // client that trickles (or never
                                        // sends) the body must not hold a
                                        // connection permit for the full
                                        // body timeout.
                                        let path = request_line_path(&headers_str);
                                        let needs_auth = path != Some("/health");
                                        if needs_auth && !headers_contain_auth(&headers_str) {
                                            let body = json!({
                                                "error": "Unauthorized: missing or invalid token. Provide 'X-Dex-Auth: <token>' or 'Authorization: Bearer <token>' header."
                                            }).to_string();
                                            write_response(
                                                &mut socket,
                                                "401 Unauthorized",
                                                None,
                                                &body,
                                            )
                                            .await;
                                            return;
                                        }
                                        // Authenticated (or public): the
                                        // body may take the full timeout.
                                        read_deadline =
                                            tokio::time::Instant::now() + REQUEST_READ_TIMEOUT;
                                        match parse_content_length(&headers_str) {
                                            Ok(cl) => content_length = Some(cl),
                                            Err("Payload exceeds 512KB limit") => {
                                                payload_too_large = true;
                                            }
                                            Err(reason) => framing_error = Some(reason),
                                        }
                                        // A framing error is final: answer
                                        // immediately instead of waiting for
                                        // a body that will never be read.
                                        if framing_error.is_some() {
                                            break;
                                        }
                                    }
                                }

                                if payload_too_large || req_bytes.len() > MAX_REQUEST_BYTES {
                                    payload_too_large = true;
                                    break;
                                }

                                if let Some(cl) = content_length {
                                    if req_bytes.len() >= header_len + cl {
                                        break;
                                    }
                                }
                            }

                            if req_bytes.is_empty() {
                                return;
                            }

                            if payload_too_large {
                                let body = json!({"error": "Payload exceeds 512KB limit"}).to_string();
                                write_response(&mut socket, "413 Payload Too Large", None, &body).await;
                                return;
                            }

                            if let Some(reason) = framing_error {
                                let body = json!({"error": reason}).to_string();
                                write_response(&mut socket, "400 Bad Request", None, &body).await;
                                return;
                            }

                            // The body must be complete: a truncated request
                            // (client closed early, or the read deadline hit)
                            // must not be parsed and executed as if it were a
                            // valid payload.
                            let cl = content_length.unwrap_or(0);
                            if req_bytes.len() < header_len + cl {
                                let body = json!({"error": "Incomplete request body"}).to_string();
                                write_response(&mut socket, "400 Bad Request", None, &body).await;
                                return;
                            }

                            // Only the declared body is parsed — trailing
                            // bytes beyond Content-Length are ignored.
                            let req_str = String::from_utf8_lossy(
                                &req_bytes[..(header_len + cl).min(req_bytes.len())],
                            );
                            // Authenticate against the *current* token store:
                            // a token revoked (or rotated) after this
                            // connection was accepted must not authenticate.
                            let tokens = shared_bridge_tokens()
                                .read()
                                .unwrap_or_else(|poisoned| poisoned.into_inner())
                                .clone();
                            let (status, allowed_origin, body) =
                                handle_request(&req_str, &runtime, &tokens).await;

                            write_response(&mut socket, status, allowed_origin, &body).await;
                        });
                    }
                });
            })
            .map_err(|e| {
                log::error!(target: "bridge", "Failed to spawn dex-local-bridge thread: {e} (bridge disabled, app continues)")
            })
            .ok();
    }
}

/// Write a complete HTTP response with a hard deadline.
///
/// Without the deadline a client that stops reading blocks `write_all`
/// forever and holds a connection permit, which lets one authenticated
/// (or even unauthenticated) peer exhaust the whole bridge.
async fn write_response(
    socket: &mut tokio::net::TcpStream,
    status: &str,
    allowed_origin: Option<String>,
    body: &str,
) {
    let cors_headers = if let Some(ref o) = allowed_origin {
        format!(
            "Access-Control-Allow-Origin: {}\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization, X-Dex-Auth\r\n",
            o
        )
    } else {
        String::new()
    };

    // Never emit a body larger than the response cap: the screenshot route
    // returns a base64 JPEG, and an oversized body would be copied into the
    // response buffer without bound.
    let (body, truncated) = if body.len() > MAX_RESPONSE_BYTES {
        (
            json!({"error": "Response too large"}).to_string(),
            true,
        )
    } else {
        (body.to_string(), false)
    };
    let _ = truncated;

    let response = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json\r\nConnection: close\r\n{}Content-Length: {}\r\n\r\n{}",
        status,
        cors_headers,
        body.len(),
        body
    );

    match tokio::time::timeout(
        RESPONSE_WRITE_TIMEOUT,
        socket.write_all(response.as_bytes()),
    )
    .await
    {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            log::debug!(target: "bridge", "response write failed: {e}");
        }
        Err(_) => {
            log::warn!(target: "bridge", "response write timed out; closing connection");
        }
    }
    let _ = socket.shutdown().await;
}

/// Extract the host from a URI authority (strips userinfo, port, brackets).
fn authority_host(authority: &str) -> &str {
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(rest) = authority.strip_prefix('[') {
        // IPv6 literal: [::1]:port
        return rest.split(']').next().unwrap_or(rest);
    }
    authority.split(['/', ':', '?', '#']).next().unwrap_or("")
}

/// Exact-host check for bridge Origin / Host validation. A prefix check
/// previously accepted `http://localhost.evil.com` as a trusted origin.
fn bridge_host_allowed(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "::1" | "tauri.localhost"
    )
}

fn bridge_origin_allowed(origin: &str) -> bool {
    let Some((scheme, authority)) = origin.split_once("://") else {
        return false;
    };
    if !matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "tauri"
    ) {
        return false;
    }
    bridge_host_allowed(authority_host(authority))
}

/// Constant-time-ish string equality (no early exit on mismatch position).
fn secrets_equal(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = (a.len() ^ b.len()) as u32;
    let max = a.len().max(b.len());
    for i in 0..max {
        let x = if i < a.len() { a[i] } else { 0 };
        let y = if i < b.len() { b[i] } else { 0 };
        diff |= (x ^ y) as u32;
    }
    diff == 0
}

/// Parse a required bridge coordinate pair: explicit integers, checked
/// i32 conversion, and inside the virtual-screen rect (negative origins
/// on secondary monitors are valid; wrapping/defaulting to (0,0) is not).
fn bridge_point(body: &Value) -> Result<(i32, i32), String> {
    let x_raw = body
        .get("x")
        .and_then(|v| v.as_i64())
        .ok_or("Missing integer 'x' in request body")?;
    let y_raw = body
        .get("y")
        .and_then(|v| v.as_i64())
        .ok_or("Missing integer 'y' in request body")?;
    let x = i32::try_from(x_raw).map_err(|_| format!("'x' out of range: {x_raw}"))?;
    let y = i32::try_from(y_raw).map_err(|_| format!("'y' out of range: {y_raw}"))?;
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
        };
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw > 0 && vh > 0 && (x < vx || y < vy || x >= vx + vw || y >= vy + vh) {
            return Err(format!(
                "Point ({x}, {y}) outside virtual screen ({vx}, {vy}, {vw}x{vh})"
            ));
        }
    }
    Ok((x, y))
}

async fn handle_request(
    req: &str,
    runtime: &Arc<ExecutionRuntime>,
    tokens: &BridgeTokens,
) -> (&'static str, Option<String>, String) {
    let mut lines = req.lines();
    let first_line = match lines.next() {
        Some(l) => l,
        None => return ("400 Bad Request", None, json!({"error": "Empty request"}).to_string()),
    };

    let parts: Vec<&str> = first_line.split_whitespace().collect();
    if parts.len() < 2 {
        return ("400 Bad Request", None, json!({"error": "Invalid HTTP request line"}).to_string());
    }

    let method = parts[0];
    let path = parts[1];

    // Parse HTTP headers
    let mut origin: Option<String> = None;
    let mut auth_header: Option<String> = None;
    let mut host_header: Option<String> = None;

    for line in lines {
        if line.is_empty() || line == "\r" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "origin" {
                origin = Some(val);
            } else if key == "authorization" || key == "x-dex-auth" {
                auth_header = Some(val);
            } else if key == "host" {
                host_header = Some(val);
            }
        }
    }

    // Host validation (anti DNS-rebinding): when present, the Host must be
    // a loopback name. Browsers always send Host; direct local clients do too.
    if let Some(ref h) = host_header {
        if !bridge_host_allowed(authority_host(h)) {
            return (
                "403 Forbidden",
                None,
                json!({"error": "Untrusted Host header"}).to_string(),
            );
        }
    }

    // Validate origin: exact host allowlist (no prefix matching)
    let allowed_origin = if let Some(ref o) = origin {
        if bridge_origin_allowed(o) {
            Some(o.clone())
        } else {
            return (
                "403 Forbidden",
                None,
                json!({"error": "Cross-origin requests from untrusted origins are blocked"}).to_string(),
            );
        }
    } else {
        None
    };

    if method == "OPTIONS" {
        return ("200 OK", allowed_origin, json!({"ok": true}).to_string());
    }

    // Authenticate sensitive API endpoints and enforce token scope:
    // a presented credential must both be valid and be allowed to call
    // this route (full tokens satisfy every scope; scoped tokens were
    // minted for one capability only).
    if path != "/health" {
        let scope = auth_header.as_deref().and_then(|auth| {
            let provided = auth
                .strip_prefix("Bearer ")
                .map(str::trim)
                .unwrap_or_else(|| auth.trim());
            tokens.authenticate(provided)
        });

        let Some(scope) = scope else {
            return (
                "401 Unauthorized",
                allowed_origin,
                json!({
                    "error": "Unauthorized: missing or invalid token. Provide 'X-Dex-Auth: <token>' or 'Authorization: Bearer <token>' header."
                }).to_string(),
            );
        };

        let required = required_scope(method, path);
        if !scope.permits(required) {
            return (
                "403 Forbidden",
                allowed_origin,
                json!({
                    "error": format!(
                        "This bridge token (scope '{}') cannot call {} {}. It requires a '{}' scope token.",
                        scope.as_str(),
                        method,
                        path,
                        required.as_str()
                    )
                }).to_string(),
            );
        }
    }

    // Consent gate for input-injection endpoints: possession of the token
    // alone is not consent to inject keystrokes/clicks/launches. The user
    // must explicitly opt in via Privacy settings. (/api/goal stays
    // available: executions remain subject to in-app autonomy/approval.)
    const ACTUATION_ROUTES: &[(&str, &str)] = &[
        ("POST", "/api/click"),
        ("POST", "/api/type"),
        ("POST", "/api/hotkey"),
        ("POST", "/api/app"),
        // Warps the user's real cursor — same consent class as click.
        ("POST", "/api/cursor"),
    ];
    if ACTUATION_ROUTES.contains(&(method, path)) {
        let allowed = crate::privacy::PrivacyGate::shared()
            .get_policy()
            .allow_bridge_actuation;
        if !allowed {
            return (
                "403 Forbidden",
                allowed_origin,
                json!({"error": "Bridge actuation is disabled. Enable 'Allow local bridge input injection' in Dex Privacy settings to use this endpoint."}).to_string(),
            );
        }
    }

    let body_str = if let Some(idx) = req.find("\r\n\r\n") {
        &req[idx + 4..]
    } else if let Some(idx) = req.find("\n\n") {
        &req[idx + 2..]
    } else {
        ""
    };

    let body_json: Value = serde_json::from_str(body_str.trim()).unwrap_or(Value::Null);

    let (status, body) = match (method, path) {
        ("GET", "/health") => (
            "200 OK",
            json!({
                "status": "ok",
                "app": "Dex",
                "version": "0.3.0",
                "platform": "windows"
            }).to_string(),
        ),

        ("GET", "/api/status") => {
            let stats = crate::native::win32::get_system_stats();
            (
                "200 OK",
                json!({
                    "cpu_usage_pct": stats.cpu_usage_pct,
                    "memory_used_mb": stats.memory_used_mb,
                    "memory_total_mb": stats.memory_total_mb,
                    "battery_pct": stats.battery_pct,
                    "cpu_temp_c": stats.cpu_temp_c,
                }).to_string(),
            )
        }

        ("GET", "/api/dictation/history") => {
            let entries = crate::voice::history::DictationHistory::new().search("", 100);
            ("200 OK", json!({ "entries": entries }).to_string())
        }

        ("GET", "/api/meetings") => {
            let items = crate::meetings::MeetingsManager::shared().list();
            ("200 OK", json!({ "meetings": items }).to_string())
        }

        ("GET", "/api/capture/history") => {
            let (enabled, items) = crate::capture::CaptureManager::shared().list_history();
            ("200 OK", json!({ "enabled": enabled, "items": items }).to_string())
        }

        ("GET", "/api/screenshot") => {
            // Privacy gate: bridge screenshots must honor the same
            // screen-capture toggle as in-app screenshot tools.
            let gate_err = crate::privacy::PrivacyGate::shared()
                .check_access(&crate::privacy::ContextRequest::new(
                    crate::privacy::SignalType::ScreenCapture,
                    crate::privacy::PurposeTag::DirectTool,
                ))
                .err()
                .map(|e| e.to_string());
            if let Some(e) = gate_err {
                (
                    "403 Forbidden",
                    json!({"error": format!("Screen capture blocked by privacy policy: {e}")}).to_string(),
                )
            } else {
                // GDI capture + JPEG encoding are synchronous and
                // allocation-heavy. Run them off the async worker threads
                // (the bridge runtime has only two) and cap how many
                // captures run at once, so concurrent screenshot requests
                // cannot starve the bridge or multiply memory.
                match bridge_capture_semaphore().try_acquire() {
                    Err(_) => (
                        "503 Service Unavailable",
                        json!({"error": "Too many concurrent screenshot requests"}).to_string(),
                    ),
                    Ok(permit) => {
                        let captured = tokio::task::spawn_blocking(move || {
                            // 4 M pixels bounds the raw bitmap (~16 MB) plus the
                            // RGB copy (~12 MB) per capture.
                            crate::native::screen_capture::capture_active_window_jpeg_base64_limited(
                                4_000_000,
                            )
                        })
                        .await;
                        drop(permit);
                        match captured {
                            Ok(Ok((b64, len, x, y, w, h))) => (
                                "200 OK",
                                json!({
                                    "base64_jpeg": b64,
                                    "bytes": len,
                                    "window_rect": { "x": x, "y": y, "width": w, "height": h }
                                }).to_string(),
                            ),
                            Ok(Err(e)) => ("500 Internal Server Error", json!({"error": e}).to_string()),
                            Err(e) => (
                                "500 Internal Server Error",
                                json!({"error": format!("Screenshot task failed: {e}")}).to_string(),
                            ),
                        }
                    }
                }
            }
        }

        ("POST", "/api/goal") => {
            let goal = body_json.get("goal").and_then(|v| v.as_str()).unwrap_or("");
            // Optional dry-run preview: plan + simulate without actuating.
            let dry_run = body_json.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(false);
            let trimmed = goal.trim();
            if trimmed.is_empty() {
                ("400 Bad Request", json!({"error": "Missing 'goal' in request body"}).to_string())
            } else if trimmed.chars().count() > MAX_GOAL_CHARS {
                (
                    "413 Payload Too Large",
                    json!({
                        "error": format!(
                            "'goal' too long ({} chars, max {MAX_GOAL_CHARS})",
                            trimmed.chars().count()
                        )
                    }).to_string(),
                )
            } else {
                match runtime.start_execution_with_options(trimmed.to_string(), dry_run).await {
                    Ok(execution_id) => (
                        "200 OK",
                        json!({
                            "execution_id": execution_id,
                            "status": "started",
                            "goal": trimmed,
                            "dry_run": dry_run
                        }).to_string(),
                    ),
                    // A run is already active (single-actuator guard): that
                    // is a conflict with current state, not a server fault.
                    // The detailed message contains the *other* run's goal
                    // text, which must not leak to a goal-scoped caller.
                    Err(e) if e.contains("already active") => {
                        (
                            "409 Conflict",
                            json!({"error": "Another execution is already active"}).to_string(),
                        )
                    }
                    // The dry-run preview cap is a rate limit, not a fault.
                    Err(e) if e.contains("concurrent dry-run previews") => {
                        (
                            "429 Too Many Requests",
                            json!({"error": e}).to_string(),
                        )
                    }
                    Err(e) => ("500 Internal Server Error", json!({"error": e}).to_string()),
                }
            }
        }

        ("POST", "/api/click") => {
            match bridge_point(&body_json) {
                Err(e) => ("400 Bad Request", json!({"error": e}).to_string()),
                Ok((x, y)) => {
            let background = body_json.get("background").and_then(|v| v.as_bool()).unwrap_or(false);

            let res = if background {
                crate::tools::computer::ComputerTool::background_click(x, y)
            } else {
                crate::native::win32::move_cursor_to(x, y);
                crate::tools::computer::ComputerTool::background_click(x, y)
            };

            match res {
                Ok(()) => (
                    "200 OK",
                    json!({"success": true, "x": x, "y": y, "background": background}).to_string(),
                ),
                Err(e) => ("500 Internal Server Error", json!({"error": e}).to_string()),
            }
                }
            }
        }

        ("POST", "/api/type") => {
            let text = body_json.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let char_count = text.chars().count();
            if char_count == 0 {
                ("400 Bad Request", json!({"error": "Missing or empty 'text' in request body"}).to_string())
            } else if char_count > 4000 {
                ("400 Bad Request", json!({"error": format!("'text' too long ({char_count} chars, max 4000)")}).to_string())
            } else {
                match crate::native::win32::type_text(text) {
                    Ok(()) => ("200 OK", json!({"success": true, "typed_chars": char_count}).to_string()),
                    Err(e) => ("500 Internal Server Error", json!({"error": e}).to_string()),
                }
            }
        }

        ("POST", "/api/hotkey") => {
            let combination = body_json.get("combination").and_then(|v| v.as_str()).unwrap_or("");
            if combination.trim().is_empty() || combination.len() > 64 {
                ("400 Bad Request", json!({"error": "Missing or invalid 'combination' in request body"}).to_string())
            } else {
                match crate::native::win32::send_hotkey(combination) {
                    Ok(()) => ("200 OK", json!({"success": true, "hotkey": combination}).to_string()),
                    Err(e) => ("400 Bad Request", json!({"error": e}).to_string()),
                }
            }
        }

        ("POST", "/api/cursor") => {
            match bridge_point(&body_json) {
                Err(e) => ("400 Bad Request", json!({"error": e}).to_string()),
                Ok((x, y)) => {
                    let label = body_json.get("label").and_then(|v| v.as_str());
                    crate::native::overlay_events::emit_overlay_point(x, y, label);
                    crate::native::win32::move_cursor_to(x, y);
                    ("200 OK", json!({"success": true, "x": x, "y": y}).to_string())
                }
            }
        }

        ("POST", "/api/rect") => {
            match bridge_point(&body_json) {
                Err(e) => ("400 Bad Request", json!({"error": e}).to_string()),
                Ok((x, y)) => {
            let width = body_json.get("width").and_then(|v| v.as_i64()).unwrap_or(100);
            let height = body_json.get("height").and_then(|v| v.as_i64()).unwrap_or(50);
            let width = i32::try_from(width).unwrap_or(100).clamp(1, 10000);
            let height = i32::try_from(height).unwrap_or(50).clamp(1, 10000);
            let label = body_json.get("label").and_then(|v| v.as_str()).unwrap_or("target");
            crate::native::overlay_events::emit_overlay_highlight(x, y, width, height, Some(label));
            ("200 OK", json!({"success": true, "x": x, "y": y, "width": width, "height": height}).to_string())
                }
            }
        }

            ("POST", "/api/app") => {
            let app = body_json.get("app").and_then(|v| v.as_str()).unwrap_or("");
            if app.trim().is_empty() {
                ("400 Bad Request", json!({"error": "Missing 'app' in request body"}).to_string())
            } else {
                // The bridge has no approval UI: only autonomy-AllowAutonomous
                // launches (friendly aliases) may run here. Explicit
                // programs/paths/shells (Tier3+) and blocked patterns are
                // refused — launch those via an in-app execution instead.
                let (_tier, decision) = crate::computer_use::AutonomyPolicy::current()
                    .evaluate_tool("launch_app", &json!({ "app_name": app }));
                match decision {
                    crate::computer_use::AutonomyDecision::AllowAutonomous
                    | crate::computer_use::AutonomyDecision::AllowWithCheckpoint => {
                        match crate::native::win32::launch_app(app) {
                            Ok(msg) => ("200 OK", json!({"success": true, "message": msg}).to_string()),
                            Err(e) => ("500 Internal Server Error", json!({"error": e}).to_string()),
                        }
                    }
                    _ => (
                        "403 Forbidden",
                        json!({"error": "Launching this program via the bridge is not permitted (only friendly app aliases are). Use an in-app execution for arbitrary programs."}).to_string(),
                    ),
                }
            }
        }

        _ => ("404 Not Found", json!({"error": format!("Route not found: {} {}", method, path)}).to_string()),
    };

    (status, allowed_origin, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_tokens() -> BridgeTokens {
        BridgeTokens {
            full: "dex_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
            goal: Some("dex_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string()),
            read: Some("dex_cccccccccccccccccccccccccccccccc".to_string()),
        }
    }

    #[test]
    fn authenticate_maps_each_token_to_its_scope() {
        let tokens = test_tokens();
        assert_eq!(
            tokens.authenticate("dex_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            Some(BridgeScope::Full)
        );
        assert_eq!(
            tokens.authenticate("dex_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"),
            Some(BridgeScope::Goal)
        );
        assert_eq!(
            tokens.authenticate("dex_cccccccccccccccccccccccccccccccc"),
            Some(BridgeScope::Read)
        );
        assert_eq!(tokens.authenticate("dex_dddddddddddddddddddddddddddddddd"), None);
        assert_eq!(tokens.authenticate(""), None);
        // Near-miss values must not authenticate.
        assert_eq!(tokens.authenticate("dex_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab"), None);
    }

    #[test]
    fn scope_permissions_are_least_privilege() {
        assert!(BridgeScope::Full.permits(BridgeScope::Full));
        assert!(BridgeScope::Full.permits(BridgeScope::Goal));
        assert!(BridgeScope::Full.permits(BridgeScope::Read));
        assert!(BridgeScope::Goal.permits(BridgeScope::Goal));
        assert!(!BridgeScope::Goal.permits(BridgeScope::Full));
        assert!(!BridgeScope::Goal.permits(BridgeScope::Read));
        assert!(BridgeScope::Read.permits(BridgeScope::Read));
        assert!(!BridgeScope::Read.permits(BridgeScope::Goal));
        assert!(!BridgeScope::Read.permits(BridgeScope::Full));
    }

    #[test]
    fn required_scopes_match_route_inventory() {
        assert_eq!(required_scope("GET", "/api/status"), BridgeScope::Read);
        assert_eq!(required_scope("POST", "/api/goal"), BridgeScope::Goal);
        assert_eq!(required_scope("GET", "/api/screenshot"), BridgeScope::Full);
        assert_eq!(required_scope("POST", "/api/click"), BridgeScope::Full);
        assert_eq!(required_scope("POST", "/api/type"), BridgeScope::Full);
        assert_eq!(required_scope("POST", "/api/hotkey"), BridgeScope::Full);
        assert_eq!(required_scope("POST", "/api/app"), BridgeScope::Full);
        assert_eq!(required_scope("POST", "/api/cursor"), BridgeScope::Full);
        assert_eq!(required_scope("POST", "/api/rect"), BridgeScope::Full);
        assert_eq!(required_scope("GET", "/nope"), BridgeScope::Full);
    }

    #[test]
    fn scoped_parse_accepts_only_mintable_scopes() {
        assert_eq!(BridgeScope::parse_scoped("goal"), Ok(BridgeScope::Goal));
        assert_eq!(BridgeScope::parse_scoped(" READ "), Ok(BridgeScope::Read));
        assert!(BridgeScope::parse_scoped("full").is_err());
        assert!(BridgeScope::parse_scoped("admin").is_err());
        assert!(BridgeScope::parse_scoped("").is_err());
    }

    #[test]
    fn token_file_validation_rejects_planted_values() {
        let dir = std::env::temp_dir().join(format!("dex_bridge_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.token");
        std::fs::write(&good, "dex_0123456789abcdef0123456789abcdef\n").unwrap();
        assert_eq!(
            read_valid_token(&good).as_deref(),
            Some("dex_0123456789abcdef0123456789abcdef")
        );
        let bad = dir.join("bad.token");
        std::fs::write(&bad, "let-me-in-please-1234").unwrap();
        assert_eq!(read_valid_token(&bad), None, "planted tokens must be ignored");
        let missing = dir.join("missing.token");
        assert_eq!(read_valid_token(&missing), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn handle_request_enforces_scope_before_routing() {
        let runtime = Arc::new(ExecutionRuntime::new_offline_in_memory());
        let tokens = test_tokens();

        // Read token cannot start goals.
        let req = "POST /api/goal HTTP/1.1\r\nHost: 127.0.0.1:32123\r\nX-Dex-Auth: dex_cccccccccccccccccccccccccccccccc\r\nContent-Length: 2\r\n\r\n{}";
        let (status, _, body) = handle_request(req, &runtime, &tokens).await;
        assert_eq!(status, "403 Forbidden");
        assert!(body.contains("scope"), "unexpected body: {body}");

        // Goal token cannot raw-type (that is the point of scoping).
        let goal_tok = tokens.goal.clone().expect("goal token present");
        let req = format!(
            "POST /api/type HTTP/1.1\r\nHost: 127.0.0.1:32123\r\nAuthorization: Bearer {}\r\nContent-Length: 2\r\n\r\n{{}}",
            goal_tok
        );
        let (status, _, body) = handle_request(&req, &runtime, &tokens).await;
        assert_eq!(status, "403 Forbidden");
        assert!(body.contains("'goal'"), "unexpected body: {body}");

        // Unknown token is still a plain 401.
        let req = "GET /api/status HTTP/1.1\r\nHost: 127.0.0.1:32123\r\nX-Dex-Auth: dex_dddddddddddddddddddddddddddddddd\r\n\r\n";
        let (status, _, _) = handle_request(req, &runtime, &tokens).await;
        assert_eq!(status, "401 Unauthorized");

        // Read token passes scope for status (200 with stats payload).
        let req = "GET /api/status HTTP/1.1\r\nHost: 127.0.0.1:32123\r\nX-Dex-Auth: dex_cccccccccccccccccccccccccccccccc\r\n\r\n";
        let (status, _, body) = handle_request(req, &runtime, &tokens).await;
        assert_eq!(status, "200 OK", "body: {body}");
    }

    #[tokio::test]
    async fn goal_endpoint_rejects_invalid_input_without_leaking_other_runs() {
        let runtime = Arc::new(ExecutionRuntime::new_offline_in_memory());
        let tokens = test_tokens();
        let goal_tok = tokens.goal.clone().expect("goal token present");

        // Whitespace-only goal -> 400 (not a 500 from the runtime).
        let req = format!(
            "POST /api/goal HTTP/1.1\r\nHost: 127.0.0.1:32123\r\nX-Dex-Auth: {goal_tok}\r\nContent-Length: 15\r\n\r\n{{\"goal\":\"   \"}}"
        );
        let (status, _, body) = handle_request(&req, &runtime, &tokens).await;
        assert_eq!(status, "400 Bad Request", "body: {body}");

        // Oversized goal -> 413, rejected before it reaches the runtime.
        let long_goal = "x".repeat(MAX_GOAL_CHARS + 10);
        let payload = json!({ "goal": long_goal }).to_string();
        let req = format!(
            "POST /api/goal HTTP/1.1\r\nHost: 127.0.0.1:32123\r\nX-Dex-Auth: {goal_tok}\r\nContent-Length: {}\r\n\r\n{}",
            payload.len(),
            payload
        );
        let (status, _, body) = handle_request(&req, &runtime, &tokens).await;
        assert_eq!(status, "413 Payload Too Large", "body: {body}");
    }

    #[test]
    fn request_framing_rejects_ambiguous_bodies() {
        // These checks mirror the framing validation in the accept loop:
        // duplicate Content-Length headers, invalid values and
        // Transfer-Encoding are all refused before routing.
        assert!(parse_content_length("Content-Length: 5\r\nContent-Length: 7").is_err());
        assert!(parse_content_length("Content-Length: abc").is_err());
        assert!(parse_content_length("Transfer-Encoding: chunked").is_err());
        assert_eq!(
            parse_content_length("Content-Length: 12").expect("valid length"),
            12
        );
        assert_eq!(
            parse_content_length("X-Other: 1").expect("no body"),
            0
        );
    }

    #[test]
    fn early_auth_gate_recognises_paths_and_credentials() {
        let headers = "GET /api/status HTTP/1.1\r\nHost: 127.0.0.1:32123\r\nX-Dex-Auth: dex_abc";
        assert_eq!(request_line_path(headers), Some("/api/status"));
        assert!(headers_contain_auth(headers));

        // Case-insensitive header names.
        assert!(headers_contain_auth(
            "POST /api/goal HTTP/1.1\r\nauthorization: Bearer dex_abc"
        ));

        // No credential at all: the connection is rejected before the body
        // is read, so it cannot hold a permit while trickling bytes.
        assert!(!headers_contain_auth(
            "GET /api/status HTTP/1.1\r\nHost: 127.0.0.1:32123"
        ));

        // The health endpoint needs no credential.
        assert_eq!(
            request_line_path("GET /health HTTP/1.1\r\nHost: 127.0.0.1:32123"),
            Some("/health")
        );
        assert_eq!(request_line_path("garbage"), None);
    }
}
