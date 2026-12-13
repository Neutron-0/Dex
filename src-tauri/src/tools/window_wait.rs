//! `wait_for_window`: deterministic wait for a launched app/window.
//!
//! Plans routinely do `launch_app` → `focus_window` → `type_text`. The launch
//! is asynchronous, so the focus step raced the window and failed (or typed
//! nowhere). This read-only primitive polls the visible-window list until the
//! target exists or a bounded timeout expires, and returns the window record
//! so the next step can focus/verify the exact handle.

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::native::win32;
use async_trait::async_trait;
use serde_json::json;
use std::time::{Duration, Instant};

const DEFAULT_TIMEOUT_MS: u64 = 5_000;
const MAX_TIMEOUT_MS: u64 = 30_000;
const POLL_INTERVAL_MS: u64 = 150;

pub struct WaitForWindowTool;

#[async_trait]
impl Tool for WaitForWindowTool {
    fn id(&self) -> &'static str {
        "wait_for_window"
    }

    fn name(&self) -> &'static str {
        "Wait For Window"
    }

    fn description(&self) -> &'static str {
        "Wait until a window matching a title/process appears (read-only). Use between launch_app and focus_window/type_text instead of racing the launch."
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
                    "description": "Window title substring, process name (e.g. 'notepad.exe'), or app alias (e.g. 'chrome')"
                },
                "timeout_ms": {
                    "type": "integer",
                    "description": "Max wait in milliseconds (default 5000, max 30000)"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let query = ["query", "title", "app_name", "name"]
            .iter()
            .find_map(|key| args.get(*key).and_then(|v| v.as_str()))
            .map(str::trim)
            .ok_or_else(|| {
                ToolError::InvalidArguments("Missing 'query' (window title or process)".into())
            })?;
        if query.is_empty() {
            // Empty query would match the first visible window and report a
            // vacuous success.
            return Err(ToolError::InvalidArguments("'query' must not be empty".into()));
        }

        // Strict parsing: an unparseable timeout is a caller bug, not a cue to
        // silently use the default.
        let timeout_ms = match args.get("timeout_ms") {
            None => DEFAULT_TIMEOUT_MS,
            Some(value) => value.as_u64().ok_or_else(|| {
                ToolError::InvalidArguments("'timeout_ms' must be a non-negative integer".into())
            })?,
        }
        .clamp(100, MAX_TIMEOUT_MS);

        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            crate::cancel::check()
                .map_err(|reason| ToolError::ExecutionFailed(format!("wait_for_window {reason}")))?;

            if let Some(hwnd) = win32::find_window_by_query(query) {
                if let Some(info) = win32::list_windows().into_iter().find(|w| w.hwnd == hwnd) {
                    let summary = format!(
                        "Window appeared after waiting: '{}' ({}), hwnd {}",
                        info.title, info.process_name, info.hwnd
                    );
                    return Ok(ToolOutput::with_data(
                        summary,
                        serde_json::to_value(&info).unwrap_or_default(),
                    ));
                }
            }

            if Instant::now() >= deadline {
                let visible: Vec<String> = win32::list_windows()
                    .iter()
                    .take(8)
                    .map(|w| format!("'{}' ({})", w.title, w.process_name))
                    .collect();
                return Err(ToolError::ExecutionFailed(format!(
                    "Timed out after {timeout_ms}ms waiting for window '{query}'. Visible: {}",
                    visible.join(", ")
                )));
            }

            tokio::time::sleep(Duration::from_millis(POLL_INTERVAL_MS)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn wait_for_window_rejects_empty_and_unknown_queries() {
        let tool = WaitForWindowTool;
        assert!(tool.execute(json!({ "query": "   " })).await.is_err());
        assert!(tool.execute(json!({})).await.is_err());
        assert!(
            tool.execute(json!({ "query": "notepad.exe", "timeout_ms": "soon" }))
                .await
                .is_err(),
            "non-numeric timeout must be rejected, not defaulted"
        );

        // Fast timeout path: must fail, not report a bogus match.
        let started = Instant::now();
        let err = tool
            .execute(json!({
                "query": "definitely-not-a-real-window-xyz",
                "timeout_ms": 200
            }))
            .await
            .expect_err("unknown window must time out");
        let message = format!("{err:?}");
        assert!(message.contains("Timed out"), "unexpected error: {message}");
        assert!(
            started.elapsed() < Duration::from_millis(5_000),
            "bounded wait must respect its timeout"
        );
    }
}
