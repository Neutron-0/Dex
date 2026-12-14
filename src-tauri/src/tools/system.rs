//! System & Win32 Tools

use async_trait::async_trait;
use serde_json::json;
use crate::context::Win32ContextCollector;
use crate::native::win32;
use crate::privacy::{PrivacyGate, PurposeTag};
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct SystemStatsTool;
#[async_trait]
impl Tool for SystemStatsTool {
    fn id(&self) -> &'static str { "get_system_stats" }
    fn name(&self) -> &'static str { "Get System Stats" }
    fn description(&self) -> &'static str { "Inspect CPU usage, memory utilization, and battery status." }
    fn category(&self) -> ToolCategory { ToolCategory::System }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {}
        })
    }
    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let stats = win32::get_system_stats();
        let battery_str = stats.battery_pct.map(|p| format!(", Battery: {p}%")).unwrap_or_default();
        let temp_str = stats
            .cpu_temp_c
            .map(|t| format!(" ({:.1}°C)", t))
            .unwrap_or_default();
        let summary = format!(
            "CPU: {:.1}%{}, Memory: {}MB / {}MB{}",
            stats.cpu_usage_pct, temp_str, stats.memory_used_mb, stats.memory_total_mb, battery_str
        );
        Ok(ToolOutput::with_data(summary, serde_json::to_value(&stats).unwrap_or_default()))
    }
}

pub struct ListWindowsTool;
#[async_trait]
impl Tool for ListWindowsTool {
    fn id(&self) -> &'static str { "list_windows" }
    fn name(&self) -> &'static str { "List Desktop Windows" }
    fn description(&self) -> &'static str { "List visible top-level application windows on the desktop." }
    fn category(&self) -> ToolCategory { ToolCategory::Windows }
    fn input_schema(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let windows = win32::list_windows();
        let summary = format!("Found {} active windows:\n{}", windows.len(), windows.iter().take(15).map(|w| format!("- {}", w.title)).collect::<Vec<_>>().join("\n"));
        Ok(ToolOutput::with_data(summary, serde_json::to_value(&windows).unwrap_or_default()))
    }
}

pub struct FocusWindowTool;
#[async_trait]
impl Tool for FocusWindowTool {
    fn id(&self) -> &'static str { "focus_window" }
    fn name(&self) -> &'static str { "Focus Window" }
    fn description(&self) -> &'static str { "Bring an application window to the foreground by its title." }
    fn category(&self) -> ToolCategory { ToolCategory::Windows }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["title"],
            "properties": { "title": { "type": "string", "description": "Title query of the window" } }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let title = args
            .get("title")
            .or_else(|| args.get("title_query"))
            .or_else(|| args.get("window"))
            .or_else(|| args.get("name"))
            .or_else(|| args.get("app"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'title' parameter".into()))?;
        if title.trim().is_empty() {
            return Err(ToolError::InvalidArguments("'title' must not be empty".into()));
        }
        win32::focus_window(title).map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(format!("Brought window '{title}' to foreground")))
    }
}

pub struct TypeTextTool;
#[async_trait]
impl Tool for TypeTextTool {
    fn id(&self) -> &'static str { "type_text" }
    fn name(&self) -> &'static str { "Type Text" }
    fn description(&self) -> &'static str { "Simulate typing text into the currently active application. Optionally refuse unless a given app/window is foreground." }
    fn category(&self) -> ToolCategory { ToolCategory::System }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["text"],
            "properties": {
                "text": { "type": "string", "description": "Text to type" },
                "expected_app": {
                    "type": "string",
                    "description": "Optional guard: refuse to type unless this app name (e.g. 'notepad') or window title is the foreground window"
                }
            }
        })
    }
    fn requires_approval(&self, _args: &serde_json::Value) -> bool { true }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let text = args.get("text").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'text'".into()))?;
        if text.is_empty() {
            return Err(ToolError::InvalidArguments("'text' must not be empty".into()));
        }
        // Bound typing volume: keystroke streaming is slow even at small
        // delays, and an unbounded payload turns cancel latency into
        // minutes of unwanted input. (Bridge /api/type caps lower, 4000.)
        const MAX_TYPE_CHARS: usize = 100_000;
        let char_count = text.chars().count();
        if char_count > MAX_TYPE_CHARS {
            return Err(ToolError::InvalidArguments(format!(
                "'text' too long ({char_count} chars, max {MAX_TYPE_CHARS})"
            )));
        }
        // Typing has no target on Win32: without a guard, focus theft sends
        // the text to whatever window happens to be active. Check right
        // before dispatch so the refusal names the mismatch. An explicitly
        // provided but empty expected_app is a caller bug — reject it
        // instead of silently dropping the guard.
        if let Some(expected_value) = args
            .get("expected_app")
            .or_else(|| args.get("expected_window"))
            .or_else(|| args.get("app_name"))
        {
            let expected = expected_value.as_str().ok_or_else(|| {
                ToolError::InvalidArguments("'expected_app' must be a string".into())
            })?;
            if expected.trim().is_empty() {
                return Err(ToolError::InvalidArguments(
                    "'expected_app' must not be empty when provided".into(),
                ));
            }
            win32::assert_foreground_matches(expected).map_err(ToolError::ExecutionFailed)?;
        }
        win32::type_text(text).map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(format!("Typed {} characters into active window", text.len())))
    }
}

pub struct ActiveContextTool;
#[async_trait]
impl Tool for ActiveContextTool {
    fn id(&self) -> &'static str { "get_active_context" }
    fn name(&self) -> &'static str { "Get Active Context" }
    fn description(&self) -> &'static str { "Inspect active foreground window, current application, and workspace directory." }
    fn category(&self) -> ToolCategory { ToolCategory::System }
    fn input_schema(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let gate = PrivacyGate::shared();
        let snapshot = Win32ContextCollector::collect(PurposeTag::DirectTool, gate);
        let app_name = snapshot.foreground_app.as_ref().map(|a| a.process_name.as_str()).unwrap_or("None");
        let title = snapshot.window_title.as_deref().unwrap_or("None");
        let summary = format!("Active App: {app_name}, Title: '{title}'");
        Ok(ToolOutput::with_data(summary, serde_json::to_value(&snapshot).unwrap_or_default()))
    }
}
