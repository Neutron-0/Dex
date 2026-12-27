//! Reusable, Tested Computer-Use Routines (Milestone 2).
//!
//! Each routine dispatches through the authoritative `ToolRegistry` following
//! Dex's reliability order: direct command/API -> UI Automation -> browser
//! bridge -> screenshot & click.

use serde_json::json;

use crate::tools::{ToolError, ToolOutput, ToolRegistry};

pub async fn open_app(registry: &ToolRegistry, app_name: &str) -> Result<ToolOutput, ToolError> {
    registry
        .execute_approved("launch_app", json!({ "app_name": app_name }))
        .await
}

pub async fn focus_window(
    registry: &ToolRegistry,
    title_or_process: &str,
) -> Result<ToolOutput, ToolError> {
    registry
        .execute_approved("focus_window", json!({ "title": title_or_process }))
        .await
}

/// Find a UI element via UIA first (`find_ui_element` + `ui_automation_actuator`).
pub async fn find_and_click(
    registry: &ToolRegistry,
    element_name: &str,
) -> Result<ToolOutput, ToolError> {
    if let Ok(found) = registry
        .execute_approved("find_ui_element", json!({ "name": element_name }))
        .await
    {
        if !found.summary.trim().is_empty() {
            if let Ok(clicked) = registry
                .execute_approved(
                    "ui_automation_actuator",
                    json!({ "action": "invoke", "name": element_name }),
                )
                .await
            {
                return Ok(clicked);
            }
        }
    }
    Err(ToolError::ExecutionFailed(format!(
        "Element '{element_name}' not found via UIA; use vlm_visual_ground + computer click fallback"
    )))
}

pub async fn type_text(registry: &ToolRegistry, text: &str) -> Result<ToolOutput, ToolError> {
    registry
        .execute_approved("type_text", json!({ "text": text }))
        .await
}

pub async fn copy_between_apps(
    registry: &ToolRegistry,
    source_app: &str,
    dest_app: &str,
) -> Result<ToolOutput, ToolError> {
    registry
        .execute_approved(
            "multi_app_orchestrator",
            json!({
                "action": "switch_and_copy",
                "source_app": source_app,
                "target_app": dest_app
            }),
        )
        .await
}

pub async fn save_file(
    registry: &ToolRegistry,
    path: &str,
    content: &str,
) -> Result<ToolOutput, ToolError> {
    registry
        .execute("write_file", json!({ "path": path, "content": content }))
        .await
}

pub async fn search_files(
    registry: &ToolRegistry,
    directory: &str,
    pattern: &str,
) -> Result<ToolOutput, ToolError> {
    registry
        .execute_approved(
            "search_files",
            json!({ "directory": directory, "pattern": pattern }),
        )
        .await
}

pub async fn open_url(registry: &ToolRegistry, url: &str) -> Result<ToolOutput, ToolError> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err(ToolError::InvalidArguments(
            "open_url requires http:// or https:// URL".into(),
        ));
    }
    registry
        .execute_approved(
            "browser_tabs",
            json!({ "action": "open", "url": trimmed }),
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::create_default_tool_registry;

    #[tokio::test]
    async fn routines_validate_and_save_file_gates_approval_outside_workspace() {
        let reg = create_default_tool_registry();
        // open_url rejects non-http schemes
        assert!(open_url(&reg, "javascript:alert(1)").await.is_err());

        // search_files works on src-tauri/src
        let found = search_files(&reg, "src", "llama_server").await;
        assert!(found.is_ok());

        // save_file via plain execute() outside workspace or unapproved is gated
        let outside = save_file(&reg, "C:\\Windows\\System32\\evil.txt", "x").await;
        assert!(outside.is_err());
    }
}
