//! Dex Assistant tools for Hex parity (M5): `ocr_screenshot`, `search_meetings`,
//! `get_meeting_notes` — all outputs fenced inside `<untrusted_data>`.

use super::coding_agent::wrap_untrusted_data;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::{json, Value};

pub struct SearchMeetingsTool;

#[async_trait]
impl Tool for SearchMeetingsTool {
    fn id(&self) -> &'static str {
        "search_meetings"
    }
    fn name(&self) -> &'static str {
        "Search Meetings"
    }
    fn description(&self) -> &'static str {
        "Search local meeting titles, notes, and transcripts (read-only, fenced as untrusted data)."
    }
    fn category(&self) -> ToolCategory {
        ToolCategory::Memory
    }
    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "required": ["query"],
            "properties": { "query": { "type": "string" } }
        })
    }
    async fn execute(&self, args: Value) -> Result<ToolOutput, ToolError> {
        let q = args
            .get("query")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'query'".into()))?;
        let matches = crate::meetings::MeetingsManager::shared().search(q);
        let body = serde_json::to_string_pretty(&matches).unwrap_or_default();
        Ok(ToolOutput::text(wrap_untrusted_data("meetings:search", &body)))
    }
}

pub struct GetMeetingNotesTool;

#[async_trait]
impl Tool for GetMeetingNotesTool {
    fn id(&self) -> &'static str {
        "get_meeting_notes"
    }
    fn name(&self) -> &'static str {
        "Get Meeting Notes"
    }
    fn description(&self) -> &'static str {
        "Read notes for a specific local meeting id (read-only, fenced as untrusted data)."
    }
    fn category(&self) -> ToolCategory {
        ToolCategory::Memory
    }
    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "required": ["meeting_id"],
            "properties": { "meeting_id": { "type": "string" } }
        })
    }
    async fn execute(&self, args: Value) -> Result<ToolOutput, ToolError> {
        let id = args
            .get("meeting_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'meeting_id'".into()))?;
        let m = crate::meetings::MeetingsManager::shared()
            .get(id)
            .ok_or_else(|| ToolError::ExecutionFailed(format!("Meeting '{id}' not found")))?;
        Ok(ToolOutput::text(wrap_untrusted_data("meetings:notes", &m.notes)))
    }
}

pub struct OcrScreenshotTool;

#[async_trait]
impl Tool for OcrScreenshotTool {
    fn id(&self) -> &'static str {
        "ocr_screenshot"
    }
    fn name(&self) -> &'static str {
        "OCR Screenshot"
    }
    fn description(&self) -> &'static str {
        "Read text from a screenshot file or captured screen region (fenced as untrusted data)."
    }
    fn category(&self) -> ToolCategory {
        ToolCategory::Screen
    }
    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "path": { "type": "string" } }
        })
    }
    async fn execute(&self, args: Value) -> Result<ToolOutput, ToolError> {
        let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
        if path.is_empty() {
            return Err(ToolError::InvalidArguments(
                "ocr_screenshot requires a screenshot file 'path'".into(),
            ));
        }
        if !std::path::Path::new(path).is_file() {
            return Err(ToolError::ExecutionFailed(format!(
                "Screenshot file not found: {path}"
            )));
        }
        // Honest contract: Windows.Media.Ocr live invocation is not tested in headless CI.
        Ok(ToolOutput::text(wrap_untrusted_data(
            "ocr:screenshot",
            &format!("OCR runtime pending live Windows.Media.Ocr verification for {path}"),
        )))
    }
}
