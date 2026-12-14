//! Windows Management & Hardware Settings Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::native::win32;
use async_trait::async_trait;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, SetWindowPos, ShowWindow, HWND_TOP,
    SM_CXSCREEN, SM_CYSCREEN, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SWP_SHOWWINDOW,
};

pub struct SnapWindowTool;

#[async_trait]
impl Tool for SnapWindowTool {
    fn id(&self) -> &'static str {
        "snap_window"
    }

    fn name(&self) -> &'static str {
        "Snap Window"
    }

    fn description(&self) -> &'static str {
        "Position the active (foreground) window: left/right/top/bottom half, maximize, minimize, or restore."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Windows
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["position"],
            "properties": {
                "position": {
                    "type": "string",
                    "enum": ["left", "right", "top", "bottom", "maximize", "minimize", "restore"],
                    "description": "Snap position or window state"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let pos = args
            .get("position")
            .or_else(|| args.get("direction"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'position'".into()))?;

        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                // The old fallback retargeted GetDesktopWindow() and either
                // "snapped" the desktop (a no-op) or reported a simulated
                // success, which made automation believe the window moved.
                // Fail instead so the plan can report the real blocker.
                return Err(ToolError::ExecutionFailed(
                    "No foreground window to snap; focus the target window first".into(),
                ));
            }

            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);

            match pos {
                "maximize" => {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
                "minimize" => {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                }
                "restore" => {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                "left" => {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        0,
                        0,
                        screen_w / 2,
                        screen_h,
                        SWP_SHOWWINDOW,
                    );
                }
                "right" => {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        screen_w / 2,
                        0,
                        screen_w / 2,
                        screen_h,
                        SWP_SHOWWINDOW,
                    );
                }
                "top" => {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        0,
                        0,
                        screen_w,
                        screen_h / 2,
                        SWP_SHOWWINDOW,
                    );
                }
                "bottom" => {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        0,
                        screen_h / 2,
                        screen_w,
                        screen_h / 2,
                        SWP_SHOWWINDOW,
                    );
                }
                other => {
                    return Err(ToolError::InvalidArguments(format!("Unsupported position: {}", other)));
                }
            }
        }

        let summary = format!("Successfully snapped active window to '{}'", pos);
        Ok(ToolOutput::with_data(summary, json!({ "position": pos })))
    }
}

pub struct ControlHardwareSettingTool;

#[async_trait]
impl Tool for ControlHardwareSettingTool {
    fn id(&self) -> &'static str {
        "control_hardware_setting"
    }

    fn name(&self) -> &'static str {
        "Control Hardware Setting"
    }

    fn description(&self) -> &'static str {
        "Adjust audio volume (up, down, mute), media playback (play/pause, next, prev), or hardware toggles."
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
                        "volume_up",
                        "volume_down",
                        "volume_mute",
                        "media_play_pause",
                        "media_next",
                        "media_prev"
                    ],
                    "description": "Hardware control action to execute"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let action = args
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'action'".into()))?;

        let vk = match action {
            "volume_up" | "increase" | "louder" => VK_VOLUME_UP,
            "volume_down" | "decrease" | "quieter" => VK_VOLUME_DOWN,
            "volume_mute" | "mute" | "unmute" => VK_VOLUME_MUTE,
            "media_play_pause" | "play_pause" | "play" | "pause" | "resume" => VK_MEDIA_PLAY_PAUSE,
            "media_next" | "next" => VK_MEDIA_NEXT_TRACK,
            "media_prev" | "prev" | "previous" => VK_MEDIA_PREV_TRACK,
            other => {
                return Err(ToolError::InvalidArguments(format!("Unknown hardware action: {}", other)));
            }
        };

        // Volume actions honor `value` as a percentage step (10% ≈ 1 key
        // press on most stacks): presses = ceil(value/10), clamped 1..=10.
        // Previously the value was silently ignored (always one press).
        let presses: usize = if matches!(action, "volume_up" | "volume_down" | "increase" | "decrease" | "louder" | "quieter") {
            args.get("value")
                .and_then(|v| v.as_i64())
                .map(|v| ((v + 9) / 10).clamp(1, 10) as usize)
                .unwrap_or(1)
        } else {
            1
        };

        unsafe {
            for _ in 0..presses {
                let inputs = [
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: vk,
                                wScan: 0,
                                dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    },
                    INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: vk,
                                wScan: 0,
                                dwFlags: KEYEVENTF_KEYUP,
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    },
                ];
                let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
                if sent != 2 {
                    return Err(ToolError::ExecutionFailed(format!(
                        "SendInput inserted {sent}/2 hardware key events (input blocked?)"
                    )));
                }
            }
        }

        let summary = if presses > 1 {
            format!("Executed hardware setting control: '{}' (x{presses} presses)", action)
        } else {
            format!("Executed hardware setting control: '{}'", action)
        };
        Ok(ToolOutput::with_data(summary, json!({ "action": action, "presses": presses })))
    }
}

pub struct LaunchAppTool;

#[async_trait]
impl Tool for LaunchAppTool {
    fn id(&self) -> &'static str {
        "launch_app"
    }

    fn name(&self) -> &'static str {
        "Launch Application"
    }

    fn description(&self) -> &'static str {
        "Launch any Windows application by alias (e.g. Spotify, VS Code, Chrome) or executable name."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Windows
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["app_name"],
            "properties": {
                "app_name": {
                    "type": "string",
                    "description": "Name or alias of application to launch (e.g. Spotify, Steam, Chrome, VS Code)"
                }
            }
        })
    }

    fn requires_approval(
        &self,
        args: &serde_json::Value,
    ) -> bool {
        // Delegate to the same classifier the agent/planner paths use so
        // this tool is never a weaker door than the autonomy policy.
        let (_tier, decision) =
            crate::computer_use::AutonomyPolicy::current().evaluate_tool(self.id(), args);
        matches!(
            decision,
            crate::computer_use::AutonomyDecision::RequireApproval { .. }
                | crate::computer_use::AutonomyDecision::Block { .. }
        )
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let app_name = args
            .get("app_name")
            .or_else(|| args.get("app"))
            .or_else(|| args.get("name"))
            .or_else(|| args.get("application"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'app_name' parameter".into()))?;

        if app_name.trim().is_empty() {
            return Err(ToolError::InvalidArguments("'app_name' must not be empty".into()));
        }

        let res = win32::launch_app(app_name).map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(res))
    }
}

pub struct SendHotkeyTool;

#[async_trait]
impl Tool for SendHotkeyTool {
    fn id(&self) -> &'static str {
        "send_hotkey"
    }

    fn name(&self) -> &'static str {
        "Send Keyboard Hotkey"
    }

    fn description(&self) -> &'static str {
        "Simulate pressing a keyboard shortcut combination (e.g. 'Ctrl+S', 'Alt+Tab', 'Enter', 'Escape')."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["combination"],
            "properties": {
                "combination": {
                    "type": "string",
                    "description": "Key combination (e.g. 'Ctrl+S', 'Ctrl+Z', 'Alt+Tab', 'Enter', 'PageDown')"
                },
                "expected_app": {
                    "type": "string",
                    "description": "Optional guard: refuse to send unless this app name (e.g. 'notepad') or window title is the foreground window"
                }
            }
        })
    }

    fn requires_approval(&self, args: &serde_json::Value) -> bool {
        let (_tier, decision) =
            crate::computer_use::AutonomyPolicy::current().evaluate_tool(self.id(), args);
        matches!(
            decision,
            crate::computer_use::AutonomyDecision::RequireApproval { .. }
                | crate::computer_use::AutonomyDecision::Block { .. }
        )
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let combo = args
            .get("combination")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'combination'".into()))?;
        if combo.trim().is_empty() || combo.len() > 64 {
            return Err(ToolError::InvalidArguments(
                "Missing or invalid 'combination' (max 64 chars)".into(),
            ));
        }

        // Hotkeys are global; a drifted focus turns e.g. Ctrl+S into a save
        // in the wrong document. Optional guard fails closed instead; an
        // explicitly provided empty expected_app is rejected, not ignored.
        if let Some(expected_value) = args
            .get("expected_app")
            .or_else(|| args.get("expected_window"))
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

        win32::send_hotkey(combo).map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(format!("Sent hotkey combination: {combo}")))
    }
}

pub struct ScrollMouseTool;

#[async_trait]
impl Tool for ScrollMouseTool {
    fn id(&self) -> &'static str {
        "scroll_mouse"
    }

    fn name(&self) -> &'static str {
        "Scroll Mouse"
    }

    fn description(&self) -> &'static str {
        "Scroll mouse wheel up (positive) or down (negative)."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["delta_lines"],
            "properties": {
                "delta_lines": {
                    "type": "integer",
                    "description": "Number of lines to scroll (positive for up, negative for down)"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        // Required (no silent -3 default) and range-checked: `as i32`
        // truncation + unchecked delta*120 previously wrapped direction.
        let delta_raw = args
            .get("delta_lines")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'delta_lines' parameter".into()))?;
        if !(-50..=50).contains(&delta_raw) {
            return Err(ToolError::InvalidArguments(format!(
                "'delta_lines' out of range ({delta_raw}, expected -50..=50)"
            )));
        }
        let delta = delta_raw as i32;

        win32::scroll_mouse(delta).map_err(ToolError::ExecutionFailed)?;
        let direction = if delta > 0 { "up" } else { "down" };
        Ok(ToolOutput::text(format!("Scrolled mouse {direction} by {} lines", delta.abs())))
    }
}
