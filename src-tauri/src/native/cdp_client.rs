//! Live Chrome DevTools Protocol (CDP) Client
//!
//! Native Rust browser automation subsystem connecting to Chromium browsers (Chrome, Edge, Brave)
//! via remote debugging port (default 9222) or DevTools endpoints. Allows Dex to inspect live DOM trees,
//! click elements, fill forms, evaluate JavaScript, and automate sessions without requiring separate API keys.

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdpTab {
    pub id: String,
    pub title: String,
    pub url: String,
    #[serde(rename = "type")]
    pub target_type: String,
    #[serde(rename = "webSocketDebuggerUrl")]
    pub ws_debugger_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdpVersion {
    #[serde(rename = "Browser")]
    pub browser: Option<String>,
    #[serde(rename = "Protocol-Version")]
    pub protocol_version: Option<String>,
    #[serde(rename = "User-Agent")]
    pub user_agent: Option<String>,
    #[serde(rename = "webSocketDebuggerUrl")]
    pub ws_debugger_url: Option<String>,
}

pub struct CdpClient {
    port: u16,
    client: reqwest::Client,
}

impl Default for CdpClient {
    fn default() -> Self {
        Self::new(9222)
    }
}

/// Validate a CDP WebSocket URL before connecting.
///
/// The URL comes from the debugging server's tab list, i.e. from whatever
/// process is bound to 127.0.0.1:9222. A prefix check is not enough:
/// `ws://127.0.0.1:9222@evil.example/` passes a string-prefix test but its
/// real host is evil.example (the "127.0.0.1:9222" part is userinfo).
/// Parse properly and require a loopback host.
fn validate_cdp_ws_url(ws_url: &str) -> Result<(), String> {
    let url = reqwest::Url::parse(ws_url).map_err(|e| e.to_string())?;
    if url.scheme() != "ws" && url.scheme() != "wss" {
        return Err(format!("unsupported scheme '{}'", url.scheme()));
    }
    let host = url.host_str().unwrap_or_default();
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let is_loopback = bare.eq_ignore_ascii_case("localhost")
        || bare
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    if !is_loopback {
        return Err(format!("host '{host}' is not loopback"));
    }
    Ok(())
}

/// Read a DevTools HTTP response and turn a non-2xx status into an error.
///
/// Chrome's DevTools HTTP handler answers failures (unknown tab id, bad
/// request, browser shutting down) with 4xx/5xx plus a short plain-text
/// body. Ignoring the status would report success for an action that never
/// happened — the worst kind of failure for an automation agent.
async fn read_cdp_response(
    res: reqwest::Response,
    what: &str,
    cap: usize,
) -> Result<Vec<u8>, String> {
    let status = res.status();
    let bytes = crate::native::web::read_bytes_capped(res, cap).await?;
    if !status.is_success() {
        let snippet: String = String::from_utf8_lossy(&bytes).chars().take(200).collect();
        let snippet = snippet.trim();
        return Err(if snippet.is_empty() {
            format!("CDP {what} failed with HTTP {status}")
        } else {
            format!("CDP {what} failed with HTTP {status}: {snippet}")
        });
    }
    Ok(bytes)
}

/// Render a Rust string as a JavaScript string literal.
///
/// `{:?}` (Rust debug formatting) is not valid JavaScript for control
/// characters — Rust emits `\u{1}`, JavaScript expects `\u0001` — so a
/// selector or input text containing one would break the injected script.
fn js_string_literal(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

/// Extract a page-side exception message from a `Runtime.evaluate` result.
///
/// CDP reports JavaScript failures in `exceptionDetails` while still
/// returning a result object, so a caller that only looks at `result`
/// would treat a thrown exception as success.
fn cdp_exception_message(result: &Value) -> Option<String> {
    let details = result.get("exceptionDetails")?;
    let message = details
        .get("exception")
        .and_then(|e| e.get("description"))
        .and_then(|d| d.as_str())
        .or_else(|| details.get("text").and_then(|t| t.as_str()))
        .unwrap_or("unknown page-side exception")
        .to_string();
    Some(message)
}

/// Percent-encode a path segment (tab ids come from the debugging server;
/// an unescaped value must not be able to alter the request path).
fn encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for b in segment.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl CdpClient {
    pub fn new(port: u16) -> Self {
        Self {
            port,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                // Loopback DevTools endpoints never redirect; following one
                // would let any process on the port bounce requests outward.
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap_or_default(),
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Check if a Chrome/Edge instance is running with remote debugging enabled
    pub async fn is_available(&self) -> bool {
        let url = format!("{}/json/version", self.base_url());
        let res = match self.client.get(&url).send().await {
            Ok(res) => res,
            Err(_) => return false,
        };
        if !res.status().is_success() {
            return false;
        }
        // Any HTTP server can occupy port 9222. Require the DevTools
        // version payload so an unrelated service is never mistaken for a
        // live browser (which would silently route actions to it).
        match crate::native::web::read_bytes_capped(res, 64 * 1024).await {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                text.contains("\"Browser\"") || text.contains("\"webSocketDebuggerUrl\"")
            }
            Err(_) => false,
        }
    }

    /// Automatically spawn Opera GX, Chrome, Edge, or Brave with remote debugging if not currently running
    pub async fn ensure_browser_running(&self) -> Result<(), String> {
        if self.is_available().await {
            return Ok(());
        }

        #[cfg(target_os = "windows")]
        {
            let mut candidates: Vec<std::path::PathBuf> = Vec::new();

            // Check dynamic paths in LocalAppData & Program Files
            if let Some(p) = crate::native::win32::resolve_browser_path("opera") {
                candidates.push(p);
            }
            if let Some(p) = crate::native::win32::resolve_browser_path("chrome") {
                candidates.push(p);
            }
            if let Some(p) = crate::native::win32::resolve_browser_path("edge") {
                candidates.push(p);
            }
            if let Some(p) = crate::native::win32::resolve_browser_path("brave") {
                candidates.push(p);
            }

            // Fallback hardcoded paths
            let fallback_paths = [
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
                r"C:\Program Files\Opera GX\opera.exe",
                r"C:\Program Files (x86)\Opera GX\opera.exe",
                r"C:\Program Files\Opera\opera.exe",
            ];
            for fb in fallback_paths {
                candidates.push(std::path::PathBuf::from(fb));
            }

            let mut launched = false;
            for path in candidates {
                if path.exists() {
                    let port_flag = format!("--remote-debugging-port={}", self.port);
                    let addr_flag = "--remote-debugging-address=127.0.0.1";
                    // Per-launch random profile dir: a fixed predictable
                    // temp path can be pre-created/squatted (junction) by
                    // another local process before first launch.
                    let suffix: String = uuid::Uuid::new_v4().simple().to_string().chars().take(12).collect();
                    let profile_dir = std::env::temp_dir().join(format!("DexBrowserProfile-{suffix}"));
                    if std::fs::create_dir_all(&profile_dir).is_err() {
                        continue;
                    }
                    let profile_flag = format!("--user-data-dir={}", profile_dir.display());

                    match std::process::Command::new(&path)
                        .arg(&port_flag)
                        .arg(addr_flag)
                        .arg(&profile_flag)
                        .spawn()
                    {
                        Ok(_) => {
                            launched = true;
                            break;
                        }
                        Err(e) => {
                            log::warn!(target: "cdp", "failed to launch {}: {e}", path.display());
                            continue;
                        }
                    }
                }
            }

            if launched {
                // ~10s: a cold browser start under machine load routinely
                // exceeds the old 4.5s budget, which raced the first CDP
                // call against a half-initialized browser.
                for _ in 0..33 {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    if self.is_available().await {
                        return Ok(());
                    }
                }
            }
        }

        if self.is_available().await {
            Ok(())
        } else {
            Err(format!(
                "No Chromium browser (Opera GX, Chrome, Edge, Brave) running on port {}. Please launch your browser with '--remote-debugging-port={}'",
                self.port, self.port
            ))
        }
    }

    /// Retrieve browser version metadata
    pub async fn get_version(&self) -> Result<CdpVersion, String> {
        let url = format!("{}/json/version", self.base_url());
        let res = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("CDP connection failed: {e}"))?;

        let bytes = read_cdp_response(res, "version request", 512 * 1024).await?;
        serde_json::from_slice(&bytes)
            .map_err(|e| format!("Failed to parse CDP version: {e}"))
    }

    /// List all open browser tabs
    pub async fn get_tabs(&self) -> Result<Vec<CdpTab>, String> {
        let url = format!("{}/json/list", self.base_url());
        let res = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed to query CDP tabs: {e}"))?;

        let bytes = read_cdp_response(res, "tab list request", 512 * 1024).await?;
        let tabs: Vec<CdpTab> = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Failed to parse CDP tabs list: {e}"))?;

        // Filter for interactive pages
        Ok(tabs.into_iter().filter(|t| t.target_type == "page").collect())
    }

    /// Find an active tab matching a URL or title query (e.g. "chatgpt", "github", "spotify")
    pub async fn find_tab(&self, query: &str) -> Result<Option<CdpTab>, String> {
        let tabs = self.get_tabs().await?;
        let q = query.to_lowercase();
        Ok(tabs.into_iter().find(|t| {
            t.title.to_lowercase().contains(&q) || t.url.to_lowercase().contains(&q)
        }))
    }

    /// Open a new browser tab. Only http/https URLs are accepted: a
    /// prompt-injected plan must not open file:// tabs and then read
    /// local HTML files back through DOM inspection.
    pub async fn create_tab(&self, url: &str) -> Result<CdpTab, String> {
        let trimmed = url.trim();
        if trimmed != "about:blank" {
            let parsed = reqwest::Url::parse(trimmed)
                .map_err(|e| format!("Invalid tab URL '{url}': {e}"))?;
            if parsed.scheme() != "http" && parsed.scheme() != "https" {
                return Err(format!(
                    "Refusing to open tab with non-http(s) URL scheme '{}'",
                    parsed.scheme()
                ));
            }
        }
        // Send the *validated* value: the old code checked the trimmed URL
        // but requested the raw one, so untrimmed input bypassed the check.
        let endpoint = format!("{}/json/new?{}", self.base_url(), trimmed);
        let res = self
            .client
            .put(&endpoint)
            .send()
            .await
            .map_err(|e| format!("Failed to create new CDP tab: {e}"))?;

        let bytes = read_cdp_response(res, "new tab request", 512 * 1024).await?;
        serde_json::from_slice(&bytes)
            .map_err(|e| format!("Failed to parse new tab result: {e}"))
    }

    /// Bring a browser tab to focus
    pub async fn activate_tab(&self, tab_id: &str) -> Result<(), String> {
        let endpoint = format!(
            "{}/json/activate/{}",
            self.base_url(),
            encode_path_segment(tab_id)
        );
        let res = self
            .client
            .get(&endpoint)
            .send()
            .await
            .map_err(|e| format!("Failed to activate tab {tab_id}: {e}"))?;
        // A missing/unknown tab answers 404 — report it instead of
        // pretending the switch worked.
        read_cdp_response(res, "activate tab request", 8 * 1024).await?;
        Ok(())
    }

    /// Close a browser tab
    pub async fn close_tab(&self, tab_id: &str) -> Result<(), String> {
        let endpoint = format!(
            "{}/json/close/{}",
            self.base_url(),
            encode_path_segment(tab_id)
        );
        let res = self
            .client
            .get(&endpoint)
            .send()
            .await
            .map_err(|e| format!("Failed to close tab {tab_id}: {e}"))?;
        read_cdp_response(res, "close tab request", 8 * 1024).await?;
        Ok(())
    }

    /// Send a raw JSON-RPC 2.0 CDP command over WebSocket to the tab
    pub async fn send_cdp_command(
        ws_url: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        validate_cdp_ws_url(ws_url)
            .map_err(|e| format!("Security error: CDP WebSocket connection restricted to local loopback interface, rejected '{ws_url}': {e}"))?;

        let (mut ws_stream, _) = tokio_tungstenite::connect_async(ws_url)
            .await
            .map_err(|e| format!("WebSocket connect to CDP failed ({ws_url}): {e}"))?;

        let request_id = 1001;
        let payload = json!({
            "id": request_id,
            "method": method,
            "params": params
        });

        ws_stream
            .send(Message::Text(payload.to_string()))
            .await
            .map_err(|e| format!("Failed to send CDP message: {e}"))?;

        // Await response with timeout
        let deadline = tokio::time::sleep(Duration::from_secs(10));
        tokio::pin!(deadline);

        loop {
            tokio::select! {
                _ = &mut deadline => {
                    return Err("CDP command timed out after 10s".into());
                }
                msg = ws_stream.next() => {
                    match msg {
                        Some(Ok(Message::Text(text))) => {
                            if let Ok(parsed) = serde_json::from_str::<Value>(&text) {
                                if parsed.get("id").and_then(|v| v.as_i64()) == Some(request_id) {
                                    if let Some(err) = parsed.get("error") {
                                        return Err(format!("CDP returned error: {err}"));
                                    }
                                    return Ok(parsed.get("result").cloned().unwrap_or(Value::Null));
                                }
                            }
                        }
                        Some(Err(e)) => return Err(format!("CDP WebSocket stream error: {e}")),
                        None => return Err("CDP WebSocket stream closed unexpectedly".into()),
                        _ => {}
                    }
                }
            }
        }
    }

    /// Evaluate JavaScript expression in the tab's main world
    pub async fn evaluate(&self, ws_url: &str, script: &str) -> Result<Value, String> {
        let params = json!({
            "expression": script,
            "returnByValue": true,
            "awaitPromise": true
        });

        let result = Self::send_cdp_command(ws_url, "Runtime.evaluate", params).await?;
        // Runtime.evaluate reports page-side exceptions in `exceptionDetails`
        // while still returning a result object. Treating that as success
        // would hide a failed script behind an empty payload.
        if let Some(message) = cdp_exception_message(&result) {
            return Err(format!("JavaScript evaluation failed in the page: {message}"));
        }
        if let Some(val) = result.get("result").and_then(|r| r.get("value")) {
            Ok(val.clone())
        } else {
            Ok(result)
        }
    }

    /// Click an element in the active tab by CSS selector
    pub async fn click_element(&self, ws_url: &str, selector: &str) -> Result<String, String> {
        let selector_lit = js_string_literal(selector);
        let script = format!(
            r#"(function() {{
                const el = document.querySelector({selector_lit});
                if (!el) return {{ success: false, error: 'Element not found: ' + {selector_lit} }};
                el.scrollIntoView({{ block: 'center', inline: 'center' }});
                el.click();
                return {{ success: true, tag: el.tagName, text: (el.innerText || el.value || '').slice(0, 80) }};
            }})()"#
        );

        let res = self.evaluate(ws_url, &script).await?;
        if res.get("success").and_then(|v| v.as_bool()) == Some(true) {
            Ok(format!("Clicked element matching '{selector}'"))
        } else {
            let err = res
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("Click failed");
            Err(err.to_string())
        }
    }

    /// Fill an input or textarea element with text by CSS selector
    pub async fn fill_element(
        &self,
        ws_url: &str,
        selector: &str,
        text: &str,
    ) -> Result<String, String> {
        let selector_lit = js_string_literal(selector);
        let text_lit = js_string_literal(text);
        let script = format!(
            r#"(function() {{
                const el = document.querySelector({selector_lit});
                if (!el) return {{ success: false, error: 'Element not found: ' + {selector_lit} }};
                el.scrollIntoView({{ block: 'center', inline: 'center' }});
                el.focus();
                el.value = {text_lit};
                el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                return {{ success: true, length: {text_lit}.length }};
            }})()"#
        );

        let res = self.evaluate(ws_url, &script).await?;
        if res.get("success").and_then(|v| v.as_bool()) == Some(true) {
            Ok(format!("Filled '{selector}' with {} characters", text.len()))
        } else {
            let err = res
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("Fill failed");
            Err(err.to_string())
        }
    }

    /// Extract readable page text and title
    pub async fn extract_page_text(&self, ws_url: &str) -> Result<Value, String> {
        let script = r#"(function() {
            return {
                title: document.title,
                url: window.location.href,
                text: (document.body ? document.body.innerText : '').slice(0, 15000),
                headings: Array.from(document.querySelectorAll('h1, h2, h3')).map(h => ({
                    level: h.tagName,
                    text: h.innerText.trim()
                })).slice(0, 20)
            };
        })()"#;

        self.evaluate(ws_url, script).await
    }

    /// Inspect interactive DOM nodes (buttons, inputs, links) matching optional query
    pub async fn inspect_dom(&self, ws_url: &str, query: Option<&str>) -> Result<Value, String> {
        let q_param = query.unwrap_or("");
        let script = format!(
            r#"(function() {{
                const filter = {:?}.toLowerCase();
                const elements = Array.from(document.querySelectorAll('button, a, input, textarea, select, [role="button"]'));
                const matched = [];
                for (let i = 0; i < elements.length && matched.len < 50; i++) {{
                    const el = elements[i];
                    const rect = el.getBoundingClientRect();
                    if (rect.width <= 0 || rect.height <= 0) continue;
                    const text = (el.innerText || el.value || el.placeholder || el.getAttribute('aria-label') || '').trim();
                    const tag = el.tagName.toLowerCase();
                    const selector = el.id ? '#' + el.id : (el.className && typeof el.className === 'string' ? '.' + el.className.split(' ')[0] : tag);
                    if (!filter || text.toLowerCase().includes(filter) || tag.includes(filter) || selector.toLowerCase().includes(filter)) {{
                        matched.push({{
                            index: matched.length + 1,
                            tag: tag,
                            selector: selector,
                            text: text.slice(0, 80),
                            bounds: [Math.round(rect.left), Math.round(rect.top), Math.round(rect.width), Math.round(rect.height)]
                        }});
                    }}
                }}
                return {{ total_interactive: elements.length, matched: matched }};
            }})()"#,
            q_param
        );

        self.evaluate(ws_url, &script).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cdp_ws_url_must_be_loopback() {
        for ok in [
            "ws://127.0.0.1:9222/devtools/page/ABC",
            "ws://localhost:9222/devtools/page/ABC",
            "ws://[::1]:9222/devtools/page/ABC",
            "wss://127.0.0.1:9223/x",
        ] {
            assert!(validate_cdp_ws_url(ok).is_ok(), "must allow {ok}");
        }
        for bad in [
            // Userinfo trick that defeats a string-prefix check.
            "ws://127.0.0.1:9222@evil.example/devtools",
            "ws://evil.example:9222/devtools",
            "ws://192.168.1.20:9222/devtools",
            "http://127.0.0.1:9222/devtools",
            "not a url",
            "",
        ] {
            assert!(validate_cdp_ws_url(bad).is_err(), "must reject {bad}");
        }
    }

    #[test]
    fn path_segment_encoding_neutralizes_traversal() {
        assert_eq!(encode_path_segment("ABC123"), "ABC123");
        assert_eq!(encode_path_segment("../version"), "..%2Fversion");
        assert_eq!(encode_path_segment("a?b#c"), "a%3Fb%23c");
        assert_eq!(encode_path_segment("a b"), "a%20b");
    }

    #[test]
    fn js_string_literals_are_valid_javascript() {
        assert_eq!(js_string_literal("plain"), "\"plain\"");
        assert_eq!(js_string_literal("a\"b"), "\"a\\\"b\"");
        // Rust debug formatting would emit `\u{7}`, which is not valid
        // JavaScript — the injected script would fail to parse.
        let lit = js_string_literal("bell\u{7}");
        assert!(!lit.contains("\\u{"), "invalid JS escape in {lit}");
        assert_eq!(lit, "\"bell\\u0007\"");
    }

    #[test]
    fn page_side_exceptions_are_detected() {
        let ok = serde_json::json!({"result": {"type": "string", "value": "hi"}});
        assert!(cdp_exception_message(&ok).is_none());

        let failed = serde_json::json!({
            "result": {"type": "object", "subtype": "error"},
            "exceptionDetails": {
                "text": "Uncaught",
                "exception": {"description": "ReferenceError: nope is not defined"}
            }
        });
        let msg = cdp_exception_message(&failed).expect("exception must be reported");
        assert!(msg.contains("ReferenceError"), "unexpected message: {msg}");
    }

    #[tokio::test]
    async fn cdp_http_errors_are_not_reported_as_success() {
        let raw = "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 9\r\n\r\nnot found";
        let port = crate::utils::spawn_test_http_server(raw.to_string());
        let cdp = CdpClient::new(port);

        let err = cdp
            .activate_tab("missing-tab")
            .await
            .expect_err("a 404 must not be reported as a successful activation");
        assert!(err.contains("404"), "unexpected error: {err}");

        let err = cdp
            .close_tab("missing-tab")
            .await
            .expect_err("a 404 must not be reported as a successful close");
        assert!(err.contains("404"), "unexpected error: {err}");
    }

    #[tokio::test]
    async fn non_devtools_service_on_the_port_is_not_a_browser() {
        let raw = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 11\r\n\r\nhello world";
        let port = crate::utils::spawn_test_http_server(raw.to_string());
        let cdp = CdpClient::new(port);
        assert!(
            !cdp.is_available().await,
            "an unrelated HTTP service must not be mistaken for a live browser"
        );
    }

    #[tokio::test]
    async fn devtools_version_payload_is_recognized() {
        let payload = r#"{"Browser":"Chrome/131.0","Protocol-Version":"1.3","webSocketDebuggerUrl":"ws://127.0.0.1:9222/devtools/browser/x"}"#;
        let raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            payload.len(),
            payload
        );
        let port = crate::utils::spawn_test_http_server(raw);
        let cdp = CdpClient::new(port);
        assert!(cdp.is_available().await, "a DevTools endpoint must be detected");
    }
}
