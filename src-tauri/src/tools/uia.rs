//! Windows UI Automation Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::native::uia::UiAutomationEngine;
use async_trait::async_trait;
use serde_json::json;

pub struct FindUiElementTool;

#[async_trait]
impl Tool for FindUiElementTool {
    fn id(&self) -> &'static str {
        "find_ui_element"
    }

    fn name(&self) -> &'static str {
        "Find UI Element"
    }

    fn description(&self) -> &'static str {
        "Traverse the Windows UI Automation tree to locate buttons, textboxes, and tabs by name or query."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Windows
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["query"],
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Name or keyword of the UI control to locate"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let query = args
            .get("query")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'query'".into()))?;

        let elements = UiAutomationEngine::get_active_window_elements()
            .map_err(ToolError::ExecutionFailed)?;

        let matches: Vec<_> = elements
            .into_iter()
            .filter(|e| e.name.to_lowercase().contains(&query.to_lowercase()))
            .collect();

        let summary = format!(
            "Found {} matching UI elements for query '{}'",
            matches.len(),
            query
        );

        Ok(ToolOutput::with_data(summary, json!({ "matches": matches })))
    }
}

pub struct UiAutomationActuatorTool;

#[async_trait]
impl Tool for UiAutomationActuatorTool {
    fn id(&self) -> &'static str {
        "ui_automation_actuator"
    }

    fn name(&self) -> &'static str {
        "UI Automation Actuator"
    }

    fn description(&self) -> &'static str {
        "Invoke programmatic UI patterns (Invoke, Click) on native controls without cursor drift."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Windows
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["element_id"],
            "properties": {
                "element_id": {
                    "type": "string",
                    "description": "The unique element handle ID to actuate"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let element_id = args
            .get("element_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'element_id'".into()))?;

        let success = UiAutomationEngine::invoke_element(element_id)
            .map_err(ToolError::ExecutionFailed)?;

        // invoke_element can report false (pattern unavailable / element
        // gone); that is a failed actuation, not a successful one.
        if !success {
            return Err(ToolError::ExecutionFailed(format!(
                "UI element '{}' could not be actuated (InvokePattern unavailable or element stale)",
                element_id
            )));
        }
        let summary = format!("Successfully actuated UI element '{}'", element_id);
        Ok(ToolOutput::with_data(summary, json!({ "element_id": element_id, "success": success })))
    }
}

pub struct DumpWindowAccessibilityTreeTool;

#[async_trait]
impl Tool for DumpWindowAccessibilityTreeTool {
    fn id(&self) -> &'static str {
        "dump_window_accessibility_tree"
    }

    fn name(&self) -> &'static str {
        "Dump Window Accessibility Tree"
    }

    fn description(&self) -> &'static str {
        "Extract the complete semantic control tree of the active foreground window."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Windows
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({ "type": "object" })
    }

    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let mut elements = UiAutomationEngine::get_active_window_elements()
            .map_err(ToolError::ExecutionFailed)?;

        // Cap the dump: unbounded trees flood the model with every label on
        // screen (including sensitive window contents) and blow context.
        const MAX_DUMP_ELEMENTS: usize = 200;
        let total = elements.len();
        elements.truncate(MAX_DUMP_ELEMENTS);

        let summary = format!("Extracted {} accessible UI controls from active window (showing {}, total {})", elements.len(), elements.len(), total);
        Ok(ToolOutput::with_data(summary, json!({ "elements": elements, "total_count": total })))
    }
}
