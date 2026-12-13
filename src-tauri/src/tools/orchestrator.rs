//! Multi-Application Workflow Orchestrator
//!
//! Native window targeting (`requireWindowTarget`, `bring_to_front`) and cross-application shuttling.
//! Enables Dex to orchestrate multi-app developer workflows (such as switching between Antigravity,
//! ChatGPT, Spotify, and VS Code) using safe clipboard staging and Win32 foreground activation.

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::native::cdp_client::CdpClient;
use crate::native::win32;
use async_trait::async_trait;
use serde_json::json;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId,
    SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
};

#[link(name = "user32")]
extern "system" {
    fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: i32) -> i32;
}

pub struct MultiAppOrchestratorTool;

impl Default for MultiAppOrchestratorTool {
    fn default() -> Self {
        Self::new()
    }
}

impl MultiAppOrchestratorTool {
    pub fn new() -> Self {
        Self
    }

    /// Guaranteed Win32 foreground activation bypassing Windows focus-theft protection
    pub fn bring_window_to_front(hwnd_val: isize) -> Result<(), String> {
        unsafe {
            let target_hwnd = HWND(hwnd_val as *mut _);
            if target_hwnd.0.is_null() {
                return Err("Invalid window handle".into());
            }

            let foreground_hwnd = GetForegroundWindow();
            let foreground_thread = GetWindowThreadProcessId(foreground_hwnd, None);
            let current_thread = GetCurrentThreadId();
            let target_thread = GetWindowThreadProcessId(target_hwnd, None);

            // Attach input threads to bypass SetForegroundWindow restrictions
            if foreground_thread != target_thread {
                let _ = AttachThreadInput(foreground_thread, target_thread, 1);
                let _ = AttachThreadInput(current_thread, target_thread, 1);
            }

            let _ = ShowWindow(target_hwnd, SW_RESTORE);
            let _ = ShowWindow(target_hwnd, SW_SHOW);
            let _ = BringWindowToTop(target_hwnd);
            let _ = SetForegroundWindow(target_hwnd);
            let _ = SetFocus(target_hwnd);

            if foreground_thread != target_thread {
                let _ = AttachThreadInput(foreground_thread, target_thread, 0);
                let _ = AttachThreadInput(current_thread, target_thread, 0);
            }

            // Verify: callers (paste/type into "foreground" app) must not
            // act on the wrong window when activation silently failed.
            for _ in 0..3 {
                if GetForegroundWindow().0 == target_hwnd.0 {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err("Failed to bring target window to foreground".into())
        }
    }

    /// Safely copy text from foreground window without corrupting clipboard.
    ///
    /// Poll-for-change instead of the old clear-then-copy: clearing first
    /// destroyed non-text clipboard content (images/files/RTF) whenever the
    /// backup read returned no text. Now the user's clipboard is never
    /// written unless a copy actually lands, and it is restored only while
    /// we still own its current text.
    pub async fn copy_selection() -> Result<String, String> {
        crate::privacy::PrivacyGate::shared()
            .check_access(&crate::privacy::ContextRequest::new(
                crate::privacy::SignalType::ClipboardRead,
                crate::privacy::PurposeTag::DirectTool,
            ))
            .map_err(|e| format!("Clipboard read blocked by privacy policy: {e}"))?;
        // Capturing the foreground selection itself is the SelectedText
        // signal — gated separately from the clipboard backup read above.
        crate::privacy::PrivacyGate::shared()
            .check_access(&crate::privacy::ContextRequest::new(
                crate::privacy::SignalType::SelectedText,
                crate::privacy::PurposeTag::DirectTool,
            ))
            .map_err(|e| format!("Selected-text access blocked by privacy policy: {e}"))?;

        let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("Clipboard access failed: {e}"))?;
        let backup = clipboard.get_text().ok();

        let copy_res = win32::send_hotkey("Ctrl+C");

        // Poll until clipboard text changes (selection copied) or timeout.
        // A capture identical to the backup is indistinguishable from
        // "nothing selected" and reports empty — conservative.
        let mut captured = String::new();
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(40)).await;
            if let Ok(now) = clipboard.get_text() {
                if Some(&now) != backup.as_ref() {
                    captured = now;
                    break;
                }
            }
        }

        // Restore only if the clipboard still holds exactly what we captured
        // (ownership) and there was prior text to return to. Non-text prior
        // content: if nothing was copied, clipboard was never touched; if a
        // copy landed, the app itself replaced it — nothing safe to restore.
        if !captured.is_empty() {
            if let Some(prev) = backup.as_ref() {
                if clipboard.get_text().ok().as_ref() == Some(&captured) {
                    let _ = clipboard.set_text(prev.clone());
                }
            }
        }
        copy_res?;
        Ok(captured)
    }

    /// Safely paste text into foreground window
    pub async fn paste_text(text: &str, restore_previous: bool) -> Result<(), String> {
        if text.chars().count() > 1_000_000 {
            return Err("paste_text payload too large (max 1000000 chars)".to_string());
        }
        let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("Clipboard access failed: {e}"))?;
        let previous = if restore_previous {
            crate::privacy::PrivacyGate::shared()
                .check_access(&crate::privacy::ContextRequest::new(
                    crate::privacy::SignalType::ClipboardRead,
                    crate::privacy::PurposeTag::DirectTool,
                ))
                .map_err(|e| format!("Clipboard read blocked by privacy policy: {e}"))?;
            clipboard.get_text().ok()
        } else {
            None
        };

        clipboard.set_text(text).map_err(|e| format!("Failed to write clipboard: {e}"))?;
        // Restore the previous clipboard on EVERY path — the old code used
        // `?` on the hotkey, skipping restore and stranding our text (and
        // destroying non-text clipboard content) on failure. Restore is
        // ownership-checked: if the user copied something else in the
        // meantime, their new content wins over our restore.
        let paste_res = win32::send_hotkey("Ctrl+V");
        tokio::time::sleep(Duration::from_millis(250)).await;

        if let Some(prev) = previous.as_ref() {
            if clipboard.get_text().ok().as_deref() == Some(text) {
                let _ = clipboard.set_text(prev.clone());
            }
        }
        paste_res?;
        Ok(())
    }
}

#[async_trait]
impl Tool for MultiAppOrchestratorTool {
    fn id(&self) -> &'static str {
        "multi_app_orchestrator"
    }

    fn name(&self) -> &'static str {
        "Multi-App Orchestrator"
    }

    fn description(&self) -> &'static str {
        "Coordinate complex workflows across multiple desktop applications and browser tabs (e.g. Antigravity, ChatGPT, Spotify, VS Code). Switch focus, copy active selection, paste text, or execute end-to-end multi-app pipelines."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["action"],
            "properties": {
                "action": {
                    "type": "string",
                    "enum": [
                        "switch_app",
                        "copy_selection",
                        "paste_text",
                        "antigravity_to_chatgpt",
                        "list_targets"
                    ],
                    "description": "Multi-app action to perform"
                },
                "target_app": {
                    "type": "string",
                    "description": "Name or title substring of the target application (e.g. 'Antigravity', 'ChatGPT', 'Spotify', 'Code')"
                },
                "text": {
                    "type": "string",
                    "description": "Text content to paste or prompt"
                },
                "restore_clipboard": {
                    "type": "boolean",
                    "description": "If true, restores previous user clipboard content after pasting"
                },
                "expected_app": {
                    "type": "string",
                    "description": "paste_text only: refuse to paste unless the foreground window title/process matches this app (same guard as type_text expected_app)"
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let action = arguments
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'action' parameter".into()))?;

        match action {
            "list_targets" => {
                let windows = win32::list_windows();
                let cdp = CdpClient::default();
                let browser_tabs = if cdp.is_available().await {
                    cdp.get_tabs().await.unwrap_or_default()
                } else {
                    Vec::new()
                };

                Ok(ToolOutput::with_data(
                    format!("Discovered {} open desktop windows and {} browser tabs", windows.len(), browser_tabs.len()),
                    json!({
                        "windows": windows,
                        "browser_tabs": browser_tabs
                    }),
                ))
            }

            "switch_app" => {
                let target_app = arguments
                    .get("target_app")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ToolError::InvalidArguments("switch_app requires 'target_app'".into()))?;

                // Check desktop windows first (matching title and process name, e.g. Opera GX)
                if let Some(hwnd) = win32::find_window_by_query(target_app) {
                    Self::bring_window_to_front(hwnd).map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::text(format!("Focused desktop application '{target_app}'")));
                }

                // Check CDP browser tabs next
                let cdp = CdpClient::default();
                if cdp.is_available().await {
                    if let Ok(Some(tab)) = cdp.find_tab(target_app).await {
                        cdp.activate_tab(&tab.id).await.map_err(ToolError::ExecutionFailed)?;
                        return Ok(ToolOutput::text(format!("Focused browser tab '{}' ({})", tab.title, tab.url)));
                    }
                }

                Err(ToolError::ExecutionFailed(format!("Target application or tab matching '{target_app}' not found")))
            }

            "copy_selection" => {
                let captured = Self::copy_selection().await.map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::with_data(
                    format!("Copied {} characters from active application", captured.len()),
                    json!({
                        "copied_text": captured,
                        "length": captured.len()
                    }),
                ))
            }

            "paste_text" => {
                let text = arguments
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ToolError::InvalidArguments("paste_text requires 'text'".into()))?;
                let restore = arguments.get("restore_clipboard").and_then(|v| v.as_bool()).unwrap_or(true);

                // Optional expected_app guard (same contract as type_text):
                // after a switch_app step, refuse to paste if focus drifted
                // to a different window than the caller intended.
                if let Some(expected) = arguments
                    .get("expected_app")
                    .or_else(|| arguments.get("target_app"))
                {
                    let expected = expected.as_str().ok_or_else(|| {
                        ToolError::InvalidArguments("'expected_app' must be a string".into())
                    })?;
                    if expected.trim().is_empty() {
                        return Err(ToolError::InvalidArguments(
                            "'expected_app' must not be empty when provided".into(),
                        ));
                    }
                    win32::assert_foreground_matches(expected)
                        .map_err(ToolError::PermissionDenied)?;
                }

                Self::paste_text(text, restore).await.map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(format!("Pasted {} characters into foreground window", text.len())))
            }

            "antigravity_to_chatgpt" => {
                // 1. Focus Antigravity window
                let ag_hwnd = win32::find_window_by_title("Antigravity")
                    .or_else(|| win32::find_window_by_title("Dex"))
                    .ok_or_else(|| ToolError::ExecutionFailed("Antigravity window not found".into()))?;

                Self::bring_window_to_front(ag_hwnd).map_err(ToolError::ExecutionFailed)?;
                tokio::time::sleep(Duration::from_millis(200)).await;

                // 2. Copy active error or use provided prompt text
                let provided_text = arguments.get("text").and_then(|v| v.as_str());
                let context_text = if let Some(pt) = provided_text {
                    pt.to_string()
                } else {
                    Self::copy_selection().await.unwrap_or_default()
                };

                // 3. Switch to ChatGPT (either browser tab or app)
                let cdp = CdpClient::default();
                if cdp.is_available().await {
                    if let Ok(Some(tab)) = cdp.find_tab("chatgpt").await {
                        // Only count as switched on checked success; a failed
                        // activation must fall through to the desktop path.
                        match cdp.activate_tab(&tab.id).await {
                            Ok(()) => {
                                // Try typing directly into prompt textarea via CDP if available
                                if let Some(ws_url) = tab.ws_debugger_url {
                                    let prompt = format!("Here is the error from Antigravity:\n\n{}\n\nPlease explain what causes this and how to fix it.", context_text);
                                    match cdp.fill_element(&ws_url, "textarea, #prompt-textarea", &prompt).await {
                                        Ok(_) => {
                                            cdp.click_element(&ws_url, "button[data-testid='send-button'], button[aria-label='Send prompt']")
                                                .await
                                                .map_err(|e| ToolError::ExecutionFailed(format!("Prompt filled but send-button click failed: {e}")))?;
                                            return Ok(ToolOutput::with_data(
                                                "Successfully submitted error from Antigravity to active ChatGPT session",
                                                json!({
                                                    "flow": "antigravity_to_chatgpt",
                                                    "submitted_prompt_length": prompt.len(),
                                                    "chatgpt_url": tab.url
                                                }),
                                            ));
                                        }
                                        Err(e) => {
                                            log::warn!(target: "orchestrator", "ChatGPT prompt fill failed, falling back to desktop paste: {e}");
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                log::warn!(target: "orchestrator", "ChatGPT tab activation failed, falling back to desktop window: {e}");
                            }
                        }
                    }
                }

                if let Some(hwnd) = win32::find_window_by_title("ChatGPT") {
                    Self::bring_window_to_front(hwnd).map_err(ToolError::ExecutionFailed)?;
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    let prompt = format!("Here is the error from Antigravity:\n\n{}\n\nPlease explain how to fix it.", context_text);
                    Self::paste_text(&prompt, true).await.map_err(ToolError::ExecutionFailed)?;
                    win32::send_hotkey("Enter").map_err(ToolError::ExecutionFailed)?;
                    return Ok(ToolOutput::text("Switched to ChatGPT desktop window and submitted error prompt."));
                }

                Ok(ToolOutput::text(format!(
                    "Captured {} characters from Antigravity, but NOT submitted: no reachable ChatGPT target (start Chrome with --remote-debugging-port=9222 or open the ChatGPT window).",
                    context_text.len()
                )))
            }

            other => Err(ToolError::InvalidArguments(format!("Unknown action: {other}"))),
        }
    }
}
