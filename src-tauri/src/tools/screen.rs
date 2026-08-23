//! Screen Vision Tools

use async_trait::async_trait;
use serde_json::json;
use crate::native::screen_capture;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct TakeScreenshotTool;
#[async_trait]
impl Tool for TakeScreenshotTool {
    fn id(&self) -> &'static str { "take_screenshot" }
    fn name(&self) -> &'static str { "Take Screenshot" }
    fn description(&self) -> &'static str { "Capture full desktop screenshot to inspect what is visible on the user's screen." }
    fn category(&self) -> ToolCategory { ToolCategory::Screen }
    fn input_schema(&self) -> serde_json::Value {
        json!({ "type": "object", "properties": {} })
    }
    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let (b64, len) = screen_capture::capture_screen_base64().map_err(ToolError::ExecutionFailed)?;
        let summary = format!("Screenshot captured ({} KB)", len / 1024);
        let ref_key = format!("screenshot_{}", chrono::Utc::now().timestamp_millis());
        Ok(ToolOutput::with_payload_ref(summary, ref_key, json!({ "base64_png": b64, "bytes": len })))
    }
}
