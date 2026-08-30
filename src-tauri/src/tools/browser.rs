//! Browser Automation Tools (DOM Tree, Web Actuation, Tab Management)

use crate::native::browser_bridge::{BrowserAction, BrowserBridge};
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
        "Inspect the DOM tree, accessibility nodes, forms, buttons, and links of the active browser page."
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
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let query = arguments.get("query").and_then(|v| v.as_str());
        let bridge = BrowserBridge::new();
        let dom_nodes = bridge.get_active_dom_tree(query);

        Ok(ToolOutput::with_data(
            format!("Retrieved {} DOM elements", dom_nodes.len()),
            json!({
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
                    "description": "CSS selector or Node ID (required for click and type)"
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
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let action_type = arguments.get("action_type").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'action_type'".to_string())
        })?;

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
        "Manage browser tabs: list all open tabs, switch active tab, open new tabs, or close tabs."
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
                    "description": "Tab action: list, switch, new, or close"
                },
                "tab_id": {
                    "type": "string",
                    "description": "Target Tab ID (for switch and close actions)"
                },
                "url": {
                    "type": "string",
                    "description": "URL to open for new tab action"
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let action = arguments.get("action").and_then(|v| v.as_str()).unwrap_or("list");
        let bridge = BrowserBridge::new();

        match action {
            "list" => {
                let tabs = bridge.list_tabs();
                Ok(ToolOutput::with_data(
                    format!("Found {} open browser tabs", tabs.len()),
                    json!({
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
                Ok(ToolOutput::with_data(
                    res.message.clone(),
                    json!({ "success": res.success, "message": res.message }),
                ))
            }
            "new" => {
                let url = arguments.get("url").and_then(|v| v.as_str()).unwrap_or("about:blank");
                let res = bridge.actuate(BrowserAction::NewTab { url: url.to_string() }).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::with_data(
                    res.message.clone(),
                    json!({ "success": res.success, "message": res.message, "data": res.output_data }),
                ))
            }
            "close" => {
                let tab_id = arguments.get("tab_id").and_then(|v| v.as_str()).ok_or_else(|| {
                    ToolError::InvalidArguments("Missing 'tab_id' for close action".to_string())
                })?;
                let res = bridge.actuate(BrowserAction::CloseTab { tab_id: tab_id.to_string() }).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::with_data(
                    res.message.clone(),
                    json!({ "success": res.success, "message": res.message }),
                ))
            }
            other => Err(ToolError::InvalidArguments(format!("Unsupported tab action '{other}'"))),
        }
    }
}
