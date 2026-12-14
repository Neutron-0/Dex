//! Browser Automation Tools (DOM Tree, Live CDP Actuation, Tab Management)
//!
//! Connects to live Chrome/Edge sessions via Chrome DevTools Protocol (CDP) on port 9222,
//! allowing Dex to interact with logged-in user tabs (e.g., ChatGPT, Claude, GitHub)
//! without needing separate API keys or tokens.

use crate::native::browser_bridge::{BrowserAction, BrowserBridge};
use crate::native::cdp_client::CdpClient;
use crate::tools::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;

/// Validate a browser navigation target.
///
/// Only `http(s)` and `about:blank` are permitted. `file://`, `javascript:`
/// and `data:` URLs would let a prompt-injected plan read local files or run
/// code inside the page origin. The same rule applies to the live-CDP path
/// and the fallback bridge path — a validation gap in either one is a
/// bypass of the other.
fn validate_browser_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("Browser URL must not be empty".to_string());
    }
    if trimmed.eq_ignore_ascii_case("about:blank") {
        return Ok("about:blank".to_string());
    }
    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|e| format!("Invalid browser navigation URL '{url}': {e}"))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(format!(
            "Invalid browser navigation URL '{url}': only http://, https://, and about:blank URLs are permitted"
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(format!(
            "Invalid browser navigation URL '{url}': control characters are not permitted"
        ));
    }
    Ok(trimmed.to_string())
}

/// Pick the CDP tab to act on.
///
/// An explicitly requested tab that does not exist is an error: silently
/// falling through to the UIA/bridge fallback would act on a *different*
/// window than the caller asked for. With no explicit tab id, `None` means
/// "no page tab is open" and the caller may fall back.
fn select_cdp_tab(
    tabs: Vec<crate::native::cdp_client::CdpTab>,
    tab_id: Option<&str>,
) -> Result<Option<crate::native::cdp_client::CdpTab>, ToolError> {
    match tab_id {
        Some(tid) => tabs
            .into_iter()
            .find(|t| t.id == tid)
            .map(Some)
            .ok_or_else(|| {
                ToolError::NotFound(format!(
                    "Browser tab '{tid}' was not found among the open CDP tabs"
                ))
            }),
        None => Ok(tabs.into_iter().next()),
    }
}

pub struct BrowserDomInspectTool;

#[async_trait]
impl Tool for BrowserDomInspectTool {
    fn id(&self) -> &'static str {
        "browser_dom_inspect"
    }

    fn name(&self) -> &'static str {
        "Browser DOM Inspect"
    }

    fn description(&self) -> &'static str {
        "Inspect the live DOM tree, accessibility nodes, forms, buttons, and links of the active browser page via Chrome DevTools Protocol."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Web
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Optional search filter for tag name, element text, or CSS selector"
                },
                "tab_id": {
                    "type": "string",
                    "description": "Optional tab ID to inspect; defaults to the first active page tab"
                },
                "extract_text": {
                    "type": "boolean",
                    "description": "If true, extracts full structured page text and headings instead of element nodes"
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let query = arguments.get("query").and_then(|v| v.as_str());
        let tab_id = arguments.get("tab_id").and_then(|v| v.as_str());
        let extract_text = arguments.get("extract_text").and_then(|v| v.as_bool()).unwrap_or(false);

        let cdp = CdpClient::default();
        // Read-only inspection (Tier0) must never spawn a browser with a
        // remote-debugging port as a side effect; fall back to UIA instead.
        if cdp.is_available().await {
            let tabs = cdp.get_tabs().await.map_err(ToolError::ExecutionFailed)?;
            let tab = match select_cdp_tab(tabs, tab_id)? {
                Some(tab) => tab,
                // No page tab is open and none was requested: the caller
                // falls through to the native UIA inspection below.
                None => {
                    return fallback_dom_inspect(query);
                }
            };

            let ws_url = tab.ws_debugger_url.clone().ok_or_else(|| {
                ToolError::ExecutionFailed(format!(
                    "Browser tab '{}' exposes no DevTools WebSocket URL",
                    tab.id
                ))
            })?;

            if extract_text {
                let text_data = cdp.extract_page_text(&ws_url).await.map_err(ToolError::ExecutionFailed)?;
                let title = text_data.get("title").and_then(|v| v.as_str()).unwrap_or(&tab.title);
                return Ok(ToolOutput::with_data(
                    format!("Extracted live page content from '{title}'"),
                    json!({
                        "tab_id": tab.id,
                        "url": tab.url,
                        "content": text_data
                    }),
                ));
            }

            let dom_data = cdp.inspect_dom(&ws_url, query).await.map_err(ToolError::ExecutionFailed)?;
            let total = dom_data.get("total_interactive").and_then(|v| v.as_i64()).unwrap_or(0);
            return Ok(ToolOutput::with_data(
                format!("Retrieved {} interactive DOM elements from live tab '{}'", total, tab.title),
                json!({
                    "tab_id": tab.id,
                    "tab_title": tab.title,
                    "tab_url": tab.url,
                    "dom": dom_data
                }),
            ));
        }

        // Fallback to local UIA inspection if CDP is not currently running
        fallback_dom_inspect(query)
    }
}

/// Inspect the foreground window through Windows UI Automation when the
/// live DevTools path is unavailable.
fn fallback_dom_inspect(query: Option<&str>) -> Result<ToolOutput, ToolError> {
    if let Ok(elements) = crate::native::uia::UiAutomationEngine::get_active_window_elements() {
        let filtered: Vec<_> = if let Some(q) = query {
            let lower_q = q.to_lowercase();
            elements.into_iter().filter(|e| e.name.to_lowercase().contains(&lower_q) || e.class_name.to_lowercase().contains(&lower_q)).collect()
        } else {
            elements
        };

        return Ok(ToolOutput::with_data(
            format!("Retrieved {} interactive window elements via UI Automation (native fallback mode)", filtered.len()),
            json!({
                "mode": "native_uia",
                "element_count": filtered.len(),
                "elements": filtered,
                "note": "CDP not connected on port 9222. Operating in native Windows UIA fallback mode."
            }),
        ));
    }

    let bridge = BrowserBridge::new();
    let dom_nodes = bridge.get_active_dom_tree(query);

    Ok(ToolOutput::with_data(
        format!("Retrieved {} DOM elements (fallback bridge mode)", dom_nodes.len()),
        json!({
            "note": "CDP not connected on port 9222. Launch your browser with '--remote-debugging-port=9222' for live CDP DOM inspection.",
            "node_count": dom_nodes.len(),
            "nodes": dom_nodes
        }),
    ))
}

pub struct BrowserActuateTool;

#[async_trait]
impl Tool for BrowserActuateTool {
    fn id(&self) -> &'static str {
        "browser_actuate"
    }

    fn name(&self) -> &'static str {
        "Browser Actuate"
    }

    fn description(&self) -> &'static str {
        "Perform web actions in the active browser tab: click elements, type text into inputs, scroll the viewport, navigate to URLs, or execute JS."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Web
    }

    fn requires_approval(&self, args: &serde_json::Value) -> bool {
        // Click/type/navigate can exfiltrate or submit forms when driven by
        // prompt-injected observations; evaluate runs arbitrary JS in the
        // page origin. Scroll stays autonomous (read-only).
        let action_type = args.get("action_type").and_then(|v| v.as_str()).unwrap_or("");
        matches!(action_type, "click" | "type" | "navigate" | "evaluate")
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["action_type"],
            "properties": {
                "action_type": {
                    "type": "string",
                    "enum": ["click", "type", "scroll", "navigate", "evaluate"],
                    "description": "The browser action type to execute"
                },
                "selector": {
                    "type": "string",
                    "description": "CSS selector (e.g. '#submit', 'button[type=submit]', 'textarea') or query"
                },
                "text": {
                    "type": "string",
                    "description": "Text content to type into an input field"
                },
                "url": {
                    "type": "string",
                    "description": "Destination URL for navigation"
                },
                "delta_y": {
                    "type": "number",
                    "description": "Vertical scroll delta (positive = down, negative = up)"
                },
                "script": {
                    "type": "string",
                    "description": "JavaScript code string to evaluate in page context"
                },
                "tab_id": {
                    "type": "string",
                    "description": "Optional tab ID to target"
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let action_type = arguments.get("action_type").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'action_type'".to_string())
        })?;
        let tab_id = arguments.get("tab_id").and_then(|v| v.as_str());

        // Validate the action shape before touching the browser so an
        // unsupported action never half-executes through another path.
        match action_type {
            "click" | "type" => {
                if arguments.get("selector").and_then(|v| v.as_str()).is_none() {
                    return Err(ToolError::InvalidArguments(format!(
                        "Missing 'selector' for {action_type} action"
                    )));
                }
            }
            "navigate" => {
                let url = arguments.get("url").and_then(|v| v.as_str()).ok_or_else(|| {
                    ToolError::InvalidArguments("Missing 'url' for navigate action".to_string())
                })?;
                validate_browser_url(url).map_err(ToolError::InvalidArguments)?;
            }
            "evaluate" => {
                if arguments.get("script").and_then(|v| v.as_str()).is_none() {
                    return Err(ToolError::InvalidArguments(
                        "Missing 'script' for evaluate action".to_string(),
                    ));
                }
            }
            "scroll" => {}
            other => {
                return Err(ToolError::InvalidArguments(format!(
                    "Unsupported browser action '{other}'"
                )))
            }
        }

        let cdp = CdpClient::default();
        let _ = cdp.ensure_browser_running().await;
        if cdp.is_available().await {
            let tabs = cdp.get_tabs().await.map_err(ToolError::ExecutionFailed)?;
            let tab = match select_cdp_tab(tabs, tab_id)? {
                Some(tab) => tab,
                // No page tab open and none requested: fall through to the
                // native bridge path below.
                None => {
                    return fallback_browser_actuation(action_type, &arguments);
                }
            };
            let ws_url = tab.ws_debugger_url.clone().ok_or_else(|| {
                ToolError::ExecutionFailed(format!(
                    "Browser tab '{}' exposes no DevTools WebSocket URL",
                    tab.id
                ))
            })?;

            match action_type {
                "click" => {
                    let selector = arguments.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                        ToolError::InvalidArguments("Missing 'selector' for click action".to_string())
                    })?;
                    let msg = cdp.click_element(&ws_url, selector).await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::text(msg));
                }
                "type" => {
                    let selector = arguments.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                        ToolError::InvalidArguments("Missing 'selector' for type action".to_string())
                    })?;
                    let text = arguments.get("text").and_then(|v| v.as_str()).unwrap_or("");
                    let msg = cdp.fill_element(&ws_url, selector, text).await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::text(msg));
                }
                "evaluate" => {
                    let script = arguments.get("script").and_then(|v| v.as_str()).ok_or_else(|| {
                        ToolError::InvalidArguments("Missing 'script' for evaluate action".to_string())
                    })?;
                    let val = cdp.evaluate(&ws_url, script).await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::with_data("Evaluated JavaScript in tab", val));
                }
                "navigate" => {
                    let url = arguments.get("url").and_then(|v| v.as_str()).ok_or_else(|| {
                        ToolError::InvalidArguments("Missing 'url' for navigate action".to_string())
                    })?;
                    let trimmed = validate_browser_url(url).map_err(ToolError::InvalidArguments)?;
                    // `serde_json` produces a valid JavaScript string literal;
                    // Rust's debug formatting does not (control characters).
                    let literal = serde_json::to_string(&trimmed)
                        .map_err(|e| ToolError::InvalidArguments(format!("Invalid URL: {e}")))?;
                    let script = format!("window.location.href = {literal};");
                    cdp.evaluate(&ws_url, &script).await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::text(format!("Navigated tab to {trimmed}")));
                }
                "scroll" => {
                    let delta_y = arguments.get("delta_y").and_then(|v| v.as_f64()).unwrap_or(300.0);
                    // Bound the scroll so a runaway value cannot lock the
                    // renderer or scroll to an absurd offset.
                    let delta_y = if delta_y.is_finite() {
                        delta_y.clamp(-10_000.0, 10_000.0)
                    } else {
                        300.0
                    };
                    let script = format!("window.scrollBy({{ top: {delta_y}, behavior: 'smooth' }});");
                    match cdp.evaluate(&ws_url, &script).await {
                        Ok(_) => {
                            return Ok(ToolOutput::text(format!("Scrolled page by {}px", delta_y)));
                        }
                        Err(e) => {
                            // CDP transport/tab races (browser still
                            // starting, tab closed mid-flight) must not fail
                            // a plain scroll: the native bridge wheel-scroll
                            // is equivalent for this action.
                            log::warn!(target: "browser", "CDP scroll failed ({e}); falling back to native wheel scroll");
                            return fallback_browser_actuation(action_type, &arguments);
                        }
                    }
                }
                _ => unreachable!("action shape validated above"),
            }
        }

        fallback_browser_actuation(action_type, &arguments)
    }
}

/// Actuate the browser through the native fallback bridge (Windows UI
/// Automation) when live CDP is unavailable.
///
/// The URL policy is enforced here too: the fallback path must not be a
/// way around the http(s)-only rule enforced on the CDP path.
fn fallback_browser_actuation(
    action_type: &str,
    arguments: &serde_json::Value,
) -> Result<ToolOutput, ToolError> {
    let bridge = BrowserBridge::new();
    let action = match action_type {
        "click" => {
            let selector = arguments.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                ToolError::InvalidArguments("Missing 'selector' for click action".to_string())
            })?;
            BrowserAction::Click { selector: selector.to_string() }
        }
        "type" => {
            let selector = arguments.get("selector").and_then(|v| v.as_str()).ok_or_else(|| {
                ToolError::InvalidArguments("Missing 'selector' for type action".to_string())
            })?;
            let text = arguments.get("text").and_then(|v| v.as_str()).unwrap_or("");
            BrowserAction::Type { selector: selector.to_string(), text: text.to_string(), clear_first: true }
        }
        "scroll" => {
            let delta_y = arguments.get("delta_y").and_then(|v| v.as_f64()).unwrap_or(300.0);
            let delta_y = if delta_y.is_finite() {
                delta_y.clamp(-10_000.0, 10_000.0)
            } else {
                300.0
            };
            BrowserAction::Scroll { delta_x: 0.0, delta_y }
        }
        "navigate" => {
            let url = arguments.get("url").and_then(|v| v.as_str()).ok_or_else(|| {
                ToolError::InvalidArguments("Missing 'url' for navigate action".to_string())
            })?;
            let trimmed = validate_browser_url(url).map_err(ToolError::InvalidArguments)?;
            BrowserAction::Navigate { url: trimmed }
        }
        "evaluate" => {
            let script = arguments.get("script").and_then(|v| v.as_str()).ok_or_else(|| {
                ToolError::InvalidArguments("Missing 'script' for evaluate action".to_string())
            })?;
            BrowserAction::EvaluateScript { script: script.to_string() }
        }
        other => return Err(ToolError::InvalidArguments(format!("Unsupported browser action '{other}'"))),
    };

    match bridge.actuate(action) {
        Ok(res) => Ok(ToolOutput::with_data(
            res.message.clone(),
            json!({
                "success": res.success,
                "message": res.message,
                "data": res.output_data
            }),
        )),
        Err(e) => Err(ToolError::ExecutionFailed(e)),
    }
}

pub struct BrowserTabsTool;

#[async_trait]
impl Tool for BrowserTabsTool {
    fn id(&self) -> &'static str {
        "browser_tabs"
    }

    fn name(&self) -> &'static str {
        "Browser Tabs Management"
    }

    fn description(&self) -> &'static str {
        "Manage browser tabs via live Chrome DevTools Protocol: list all open tabs, switch active tab, open new tabs, or close tabs."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Web
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["action"],
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["list", "switch", "new", "close"],
                    "description": "Tab action to perform"
                },
                "tab_id": {
                    "type": "string",
                    "description": "ID of the tab to switch to or close"
                },
                "url": {
                    "type": "string",
                    "description": "URL to open when action is 'new'"
                }
            }
        })
    }

    fn requires_approval(&self, args: &serde_json::Value) -> bool {
        let (_tier, decision) =
            crate::computer_use::AutonomyPolicy::current().evaluate_tool(self.id(), args);
        matches!(
            decision,
            crate::computer_use::AutonomyDecision::RequireApproval { .. }
                | crate::computer_use::AutonomyDecision::Block { .. }
        )
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let action = arguments.get("action").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'action'".to_string())
        })?;

        // Validate the requested action before touching the browser.
        match action {
            "list" => {}
            "switch" | "close" => {
                if arguments.get("tab_id").and_then(|v| v.as_str()).is_none() {
                    return Err(ToolError::InvalidArguments(format!(
                        "Missing 'tab_id' for {action} action"
                    )));
                }
            }
            "new" => {
                let url = arguments.get("url").and_then(|v| v.as_str()).unwrap_or("about:blank");
                validate_browser_url(url).map_err(ToolError::InvalidArguments)?;
            }
            other => {
                return Err(ToolError::InvalidArguments(format!(
                    "Unsupported tabs action '{other}'"
                )))
            }
        }

        let cdp = CdpClient::default();
        // Only an explicit "open new tab" justifies launching a browser;
        // list/switch/close are read/navigation over what already runs.
        if action == "new" {
            let _ = cdp.ensure_browser_running().await;
        }
        if cdp.is_available().await {
            match action {
                "list" => {
                    let tabs = cdp.get_tabs().await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::with_data(
                        format!("Retrieved {} active browser tabs via CDP", tabs.len()),
                        json!({
                            "cdp_connected": true,
                            "tab_count": tabs.len(),
                            "tabs": tabs
                        }),
                    ));
                }
                "switch" => {
                    let tab_id = arguments.get("tab_id").and_then(|v| v.as_str()).ok_or_else(|| {
                        ToolError::InvalidArguments("Missing 'tab_id' for switch action".to_string())
                    })?;
                    cdp.activate_tab(tab_id).await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::text(format!("Switched to browser tab {tab_id}")));
                }
                "new" => {
                    let url = arguments.get("url").and_then(|v| v.as_str()).unwrap_or("about:blank");
                    let trimmed = validate_browser_url(url).map_err(ToolError::InvalidArguments)?;
                    let tab = cdp.create_tab(&trimmed).await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::with_data(
                        format!("Opened new browser tab to {}", tab.url),
                        json!(tab),
                    ));
                }
                "close" => {
                    let tab_id = arguments.get("tab_id").and_then(|v| v.as_str()).ok_or_else(|| {
                        ToolError::InvalidArguments("Missing 'tab_id' for close action".to_string())
                    })?;
                    cdp.close_tab(tab_id).await.map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::text(format!("Closed browser tab {tab_id}")));
                }
                _ => unreachable!("action validated above"),
            }
        }

        // Fallback to the native bridge if CDP is not available
        let bridge = BrowserBridge::new();
        match action {
            "list" => {
                let tabs = bridge.list_tabs();
                Ok(ToolOutput::with_data(
                    format!("Retrieved {} open browser tabs (fallback bridge)", tabs.len()),
                    json!({
                        "cdp_connected": false,
                        "note": "Launch Chrome with --remote-debugging-port=9222 for live browser tabs.",
                        "tab_count": tabs.len(),
                        "tabs": tabs
                    }),
                ))
            }
            "switch" => {
                let tab_id = arguments.get("tab_id").and_then(|v| v.as_str()).ok_or_else(|| {
                    ToolError::InvalidArguments("Missing 'tab_id' for switch action".to_string())
                })?;
                let res = bridge.actuate(BrowserAction::SwitchTab { tab_id: tab_id.to_string() }).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(res.message))
            }
            "new" => {
                let url = arguments.get("url").and_then(|v| v.as_str()).unwrap_or("about:blank");
                let trimmed = validate_browser_url(url).map_err(ToolError::InvalidArguments)?;
                let res = bridge.actuate(BrowserAction::NewTab { url: trimmed }).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(res.message))
            }
            "close" => {
                let tab_id = arguments.get("tab_id").and_then(|v| v.as_str()).ok_or_else(|| {
                    ToolError::InvalidArguments("Missing 'tab_id' for close action".to_string())
                })?;
                let res = bridge.actuate(BrowserAction::CloseTab { tab_id: tab_id.to_string() }).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(res.message))
            }
            other => Err(ToolError::InvalidArguments(format!("Unsupported tabs action '{other}'"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::cdp_client::CdpTab;

    fn tab(id: &str) -> CdpTab {
        CdpTab {
            id: id.to_string(),
            title: format!("Tab {id}"),
            url: "https://example.com".to_string(),
            target_type: "page".to_string(),
            ws_debugger_url: Some("ws://127.0.0.1:9222/devtools/page/x".to_string()),
        }
    }

    #[test]
    fn browser_url_policy_allows_only_http_and_about_blank() {
        assert!(validate_browser_url("https://example.com").is_ok());
        assert!(validate_browser_url("http://example.com/path?q=1").is_ok());
        assert_eq!(
            validate_browser_url("about:blank").expect("about:blank is allowed"),
            "about:blank"
        );

        for bad in [
            "file:///C:/Windows/win.ini",
            "javascript:alert(document.cookie)",
            "data:text/html,<script>alert(1)</script>",
            "chrome://settings",
            "vbscript:msgbox(1)",
            "",
            "   ",
        ] {
            assert!(
                validate_browser_url(bad).is_err(),
                "must reject '{bad}'"
            );
        }
    }

    #[test]
    fn control_characters_in_browser_urls_are_rejected() {
        assert!(validate_browser_url("https://example.com/\r\nSet-Cookie: x").is_err());
        assert!(validate_browser_url("https://example.com/\u{0}").is_err());
    }

    #[test]
    fn explicit_tab_id_must_exist() {
        let tabs = vec![tab("a"), tab("b")];

        let picked = select_cdp_tab(tabs.clone(), Some("b"))
            .expect("existing tab must be selectable")
            .expect("tab must be returned");
        assert_eq!(picked.id, "b");

        let err = select_cdp_tab(tabs.clone(), Some("missing"))
            .expect_err("an unknown explicit tab id must be an error");
        assert!(
            matches!(&err, ToolError::NotFound(m) if m.contains("missing")),
            "unexpected error: {err:?}"
        );

        // Without an explicit id the first tab is used, and "no tabs" is
        // reported as "nothing to pick" rather than an error.
        let first = select_cdp_tab(tabs, None)
            .expect("no error without an explicit tab id")
            .expect("first tab must be returned");
        assert_eq!(first.id, "a");
        assert!(select_cdp_tab(Vec::new(), None)
            .expect("no error without an explicit tab id")
            .is_none());
    }
}
