//! VLM Perception and Visual Grounding Tools

use crate::native::vlm_perception::VlmPerceptionEngine;
use crate::tools::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;

pub struct VlmVisualGroundTool;

#[async_trait]
impl Tool for VlmVisualGroundTool {
    fn id(&self) -> &'static str {
        "vlm_visual_ground"
    }

    fn name(&self) -> &'static str {
        "VLM Visual Grounding"
    }

    fn description(&self) -> &'static str {
        "Locate visual UI elements on screen via natural language descriptions (e.g. 'the green submit button', 'the search bar in settings') and return exact click coordinates."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Screen
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["target_description"],
            "properties": {
                "target_description": {
                    "type": "string",
                    "description": "Natural language visual description of the target UI element or button"
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let target_description = arguments.get("target_description").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'target_description'".to_string())
        })?;

        let engine = VlmPerceptionEngine::new();
        match engine.ground_element(target_description).await {
            Ok(grounded) => Ok(ToolOutput::with_data(
                format!("Located '{}' at ({}, {}) with confidence {:.2}", grounded.label, grounded.screen_x, grounded.screen_y, grounded.confidence),
                json!({
                    "label": grounded.label,
                    "confidence": grounded.confidence,
                    "screen_x": grounded.screen_x,
                    "screen_y": grounded.screen_y,
                    "width": grounded.width,
                    "height": grounded.height,
                    "source": format!("{:?}", grounded.source)
                }),
            )),
            Err(e) => Err(ToolError::ExecutionFailed(e)),
        }
    }
}

pub struct VlmDescribeScreenTool;

#[async_trait]
impl Tool for VlmDescribeScreenTool {
    fn id(&self) -> &'static str {
        "vlm_describe_screen"
    }

    fn name(&self) -> &'static str {
        "VLM Describe Screen"
    }

    fn description(&self) -> &'static str {
        "Provide a high-level visual description and interactive element inventory of what is currently on the screen."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Screen
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {}
        })
    }

    async fn execute(&self, _arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let engine = VlmPerceptionEngine::new();
        let summary = engine.describe_screen().await;

        Ok(ToolOutput::with_data(
            summary.high_level_description.clone(),
            json!({
                "active_window_title": summary.active_window_title,
                "detected_elements_count": summary.detected_elements_count,
                "description": summary.high_level_description,
                "suggested_actions": summary.suggested_actions
            }),
        ))
    }
}
