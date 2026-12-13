//! Native Local REST & Event Bridge
//!
//! Provides a local HTTP server on 127.0.0.1:32123 for external CLI, scripts,
//! and webhook integrations to interact with Dex directly.

use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use serde_json::{json, Value};
use crate::engine::ExecutionRuntime;

pub struct LocalBridgeServer {
    port: u16,
    runtime: Arc<ExecutionRuntime>,
    auth_token: Arc<String>,
}

fn get_or_create_bridge_token() -> String {
    if let Some(data_dir) = dirs::data_dir() {
        let dex_dir = data_dir.join("Dex");
        let path = dex_dir.join("bridge.token");
        if path.exists() {
            if let Ok(tok) = std::fs::read_to_string(&path) {
                let trimmed = tok.trim().to_string();
                // Only adopt a pre-existing token that matches the exact
                // generated format (dex_ + 32 hex chars, from a UUID).
                // Previously ANY string >= 16 chars was accepted, so a
                // planted known token was adopted permanently.
                let valid_format = trimmed.len() == 36
                    && trimmed.starts_with("dex_")
                    && trimmed[4..].chars().all(|c| c.is_ascii_hexdigit());
                if valid_format {
                    return trimmed;
                }
            }
        }
        let new_token = format!("dex_{}", uuid::Uuid::new_v4().to_string().replace('-', ""));
        let _ = std::fs::create_dir_all(&dex_dir);
        let _ = std::fs::write(&path, &new_token);
        return new_token;
    }
    format!("dex_{}", uuid::Uuid::new_v4().to_string().replace('-', ""))
}

impl LocalBridgeServer {
    pub fn new(runtime: Arc<ExecutionRuntime>) -> Self {
        let auth_token = Arc::new(get_or_create_bridge_token());
        Self {
            port: 32123,
            runtime,
            auth_token,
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
                        let runtime = self.runtime.clone();
                        let token = self.auth_token.clone();
                        tokio::spawn(async move {
                            let mut req_bytes = Vec::new();
                            let mut temp_buf = [0u8; 4096];
                            let mut content_length: Option<usize> = None;
                            let mut header_len = 0;
                            let mut payload_too_large = false;
                            let read_deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);

                            loop {
                                let read_fut = socket.read(&mut temp_buf);
                                let n = match tokio::time::timeout_at(read_deadline, read_fut).await {
                                    Ok(Ok(n)) if n > 0 => n,
                                    _ => break,
                                };
                                req_bytes.extend_from_slice(&temp_buf[..n]);

                                if content_length.is_none() {
                                    if let Some(pos) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                                        header_len = pos + 4;
                                        let headers_str = String::from_utf8_lossy(&req_bytes[..pos]);
                                        for line in headers_str.lines() {
                                            if let Some((k, v)) = line.split_once(':') {
                                                if k.trim().eq_ignore_ascii_case("content-length") {
                                                    if let Ok(cl) = v.trim().parse::<usize>() {
                                                        if cl > 524288 {
                                                            payload_too_large = true;
                                                        }
                                                        content_length = Some(cl);
                                                    }
                                                }
                                            }
                                        }
                                        if content_length.is_none() {
                                            content_length = Some(0);
                                        }
                                    }
                                }

                                if payload_too_large || req_bytes.len() > 524288 {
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
                                let response = format!(
                                    "HTTP/1.1 413 Payload Too Large\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                                    body.len(),
                                    body
                                );
                                let _ = socket.write_all(response.as_bytes()).await;
                                let _ = socket.shutdown().await;
                                return;
                            }

                            let req_str = String::from_utf8_lossy(&req_bytes);
                            let (status, allowed_origin, body) = handle_request(&req_str, &runtime, &token).await;

                            let cors_headers = if let Some(ref o) = allowed_origin {
                                format!(
                                    "Access-Control-Allow-Origin: {}\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization, X-Dex-Auth\r\n",
                                    o
                                )
                            } else {
                                String::new()
                            };

                            let response = format!(
                                "HTTP/1.1 {}\r\nContent-Type: application/json\r\nConnection: close\r\n{}Content-Length: {}\r\n\r\n{}",
                                status,
                                cors_headers,
                                body.len(),
                                body
                            );

                            let _ = socket.write_all(response.as_bytes()).await;
                            let _ = socket.shutdown().await;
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
    expected_token: &str,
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

    // Authenticate sensitive API endpoints
    if path != "/health" {
        let is_authorized = if let Some(ref auth) = auth_header {
            let provided = if let Some(stripped) = auth.strip_prefix("Bearer ") {
                stripped.trim()
            } else {
                auth.trim()
            };
            secrets_equal(provided, expected_token)
        } else {
            false
        };

        if !is_authorized {
            return (
                "401 Unauthorized",
                allowed_origin,
                json!({
                    "error": "Unauthorized: missing or invalid token. Provide 'X-Dex-Auth: <token>' or 'Authorization: Bearer <token>' header."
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
            match crate::native::screen_capture::capture_active_window_jpeg_base64() {
                Ok((b64, len, x, y, w, h)) => (
                    "200 OK",
                    json!({
                        "base64_jpeg": b64,
                        "bytes": len,
                        "window_rect": { "x": x, "y": y, "width": w, "height": h }
                    }).to_string(),
                ),
                Err(e) => ("500 Internal Server Error", json!({"error": e}).to_string()),
            }
            }
        }

        ("POST", "/api/goal") => {
            let goal = body_json.get("goal").and_then(|v| v.as_str()).unwrap_or("");
            // Optional dry-run preview: plan + simulate without actuating.
            let dry_run = body_json.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(false);
            if goal.is_empty() {
                ("400 Bad Request", json!({"error": "Missing 'goal' in request body"}).to_string())
            } else {
                match runtime.start_execution_with_options(goal.to_string(), dry_run).await {
                    Ok(execution_id) => (
                        "200 OK",
                        json!({
                            "execution_id": execution_id,
                            "status": "started",
                            "goal": goal,
                            "dry_run": dry_run
                        }).to_string(),
                    ),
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
                match crate::native::win32::launch_app(app) {
                    Ok(msg) => ("200 OK", json!({"success": true, "message": msg}).to_string()),
                    Err(e) => ("500 Internal Server Error", json!({"error": e}).to_string()),
                }
            }
        }

        _ => ("404 Not Found", json!({"error": format!("Route not found: {} {}", method, path)}).to_string()),
    };

    (status, allowed_origin, body)
}
