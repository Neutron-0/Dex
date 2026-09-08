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

impl CdpClient {
    pub fn new(port: u16) -> Self {
        Self {
            port,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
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
        self.client.get(&url).send().await.is_ok()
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
                    let profile_dir = std::env::temp_dir().join("DexBrowserProfile");
                    let _ = std::fs::create_dir_all(&profile_dir);
                    let profile_flag = format!("--user-data-dir={}", profile_dir.display());

                    let _ = std::process::Command::new(path)
                        .arg(port_flag)
                        .arg(addr_flag)
                        .arg(profile_flag)
                        .spawn();
                    launched = true;
                    break;
                }
            }

            if launched {
                for _ in 0..15 {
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

        res.json::<CdpVersion>()
            .await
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

        let tabs = res
            .json::<Vec<CdpTab>>()
            .await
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

    /// Open a new browser tab
    pub async fn create_tab(&self, url: &str) -> Result<CdpTab, String> {
        let endpoint = format!("{}/json/new?{}", self.base_url(), url);
        let res = self
            .client
            .put(&endpoint)
            .send()
            .await
            .map_err(|e| format!("Failed to create new CDP tab: {e}"))?;

        res.json::<CdpTab>()
            .await
            .map_err(|e| format!("Failed to parse new tab result: {e}"))
    }

    /// Bring a browser tab to focus
    pub async fn activate_tab(&self, tab_id: &str) -> Result<(), String> {
        let endpoint = format!("{}/json/activate/{}", self.base_url(), tab_id);
        self.client
            .get(&endpoint)
            .send()
            .await
            .map_err(|e| format!("Failed to activate tab {tab_id}: {e}"))?;
        Ok(())
    }

    /// Close a browser tab
    pub async fn close_tab(&self, tab_id: &str) -> Result<(), String> {
        let endpoint = format!("{}/json/close/{}", self.base_url(), tab_id);
        self.client
            .get(&endpoint)
            .send()
            .await
            .map_err(|e| format!("Failed to close tab {tab_id}: {e}"))?;
        Ok(())
    }

    /// Send a raw JSON-RPC 2.0 CDP command over WebSocket to the tab
    pub async fn send_cdp_command(
        ws_url: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        if !ws_url.starts_with("ws://127.0.0.1:") && !ws_url.starts_with("ws://localhost:") {
            return Err(format!("Security error: CDP WebSocket connection restricted to local loopback interface, rejected '{ws_url}'"));
        }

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
        if let Some(val) = result.get("result").and_then(|r| r.get("value")) {
            Ok(val.clone())
        } else {
            Ok(result)
        }
    }

    /// Click an element in the active tab by CSS selector
    pub async fn click_element(&self, ws_url: &str, selector: &str) -> Result<String, String> {
        let script = format!(
            r#"(function() {{
                const el = document.querySelector({:?});
                if (!el) return {{ success: false, error: 'Element not found: ' + {:?} }};
                el.scrollIntoView({{ block: 'center', inline: 'center' }});
                el.click();
                return {{ success: true, tag: el.tagName, text: (el.innerText || el.value || '').slice(0, 80) }};
            }})()"#,
            selector, selector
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
        let script = format!(
            r#"(function() {{
                const el = document.querySelector({:?});
                if (!el) return {{ success: false, error: 'Element not found: ' + {:?} }};
                el.scrollIntoView({{ block: 'center', inline: 'center' }});
                el.focus();
                el.value = {:?};
                el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                return {{ success: true, length: {:?}.length }};
            }})()"#,
            selector, selector, text, text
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
