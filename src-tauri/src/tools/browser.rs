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
        let _ = cdp.ensure_browser_running().await;
        if cdp.is_available().await {
            let tabs = cdp.get_tabs().await.map_err(ToolError::ExecutionFailed)?;
            let target_tab = if let Some(tid) = tab_id {
                tabs.into_iter().find(|t| t.id == tid)
            } else {
                tabs.into_iter().next()
            };

            if let Some(tab) = target_tab {
                if let Some(ws_url) = tab.ws_debugger_url {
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
            }
        }

        // Fallback to local UIA inspection if CDP is not currently running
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

        let cdp = CdpClient::default();
        let _ = cdp.ensure_browser_running().await;
        if cdp.is_available().await {
            let tabs = cdp.get_tabs().await.map_err(ToolError::ExecutionFailed)?;
            let target_tab = if let Some(tid) = tab_id {
                tabs.into_iter().find(|t| t.id == tid)
            } else {
                tabs.into_iter().next()
            };

            if let Some(tab) = target_tab {
                if let Some(ws_url) = tab.ws_debugger_url {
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
                            let trimmed = url.trim();
                            if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") && trimmed != "about:blank" {
                                return Err(ToolError::InvalidArguments(format!("Invalid browser navigation URL '{url}': only http://, https://, and about:blank URLs are permitted")));
                            }
                            let script = format!("window.location.href = {:?};", trimmed);
                            cdp.evaluate(&ws_url, &script).await.map_err(ToolError::ExecutionFailed)?;
                            return Ok(ToolOutput::text(format!("Navigated tab to {trimmed}")));
                        }
                        "scroll" => {
                            let delta_y = arguments.get("delta_y").and_then(|v| v.as_f64()).unwrap_or(300.0);
                            let script = format!("window.scrollBy({{ top: {}, behavior: 'smooth' }});", delta_y);
                            cdp.evaluate(&ws_url, &script).await.map_err(ToolError::ExecutionFailed)?;
                            return Ok(ToolOutput::text(format!("Scrolled page by {}px", delta_y)));
                        }
                        _ => {}
                    }
                }
            }
        }

        // Fallback to bridge actuation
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
                BrowserAction::Scroll { delta_x: 0.0, delta_y }
            }
            "navigate" => {
                let url = arguments.get("url").and_then(|v| v.as_str()).ok_or_else(|| {
                    ToolError::InvalidArguments("Missing 'url' for navigate action".to_string())
                })?;
                BrowserAction::Navigate { url: url.to_string() }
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
            crate::computer_use::AutonomyPolicy::default().evaluate_tool(self.id(), args);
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

        let cdp = CdpClient::default();
        let _ = cdp.ensure_browser_running().await;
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
                    let trimmed = url.trim();
                    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") && trimmed != "about:blank" {
                        return Err(ToolError::InvalidArguments(format!("Invalid browser navigation URL '{url}': only http://, https://, and about:blank URLs are permitted")));
                    }
                    let tab = cdp.create_tab(trimmed).await.map_err(ToolError::ExecutionFailed)?;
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
                _ => {}
            }
        }

        // Fallback to local mock bridge if CDP is not available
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
                let res = bridge.actuate(BrowserAction::NewTab { url: url.to_string() }).map_err(ToolError::ExecutionFailed)?;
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
