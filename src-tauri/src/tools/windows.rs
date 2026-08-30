//! Windows Management & Hardware Settings Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetDesktopWindow, GetForegroundWindow, GetSystemMetrics, SetWindowPos, ShowWindow, HWND_TOP,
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
        "Position and snap active or specified window to left/right half, top/bottom half, or maximize/minimize."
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
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'position'".into()))?;

        unsafe {
            let mut hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                hwnd = GetDesktopWindow();
            }
            if hwnd.0.is_null() {
                return Ok(ToolOutput::text(format!("Simulated snap window to '{}' (headless mode)", pos)));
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
            "volume_up" => VK_VOLUME_UP,
            "volume_down" => VK_VOLUME_DOWN,
            "volume_mute" => VK_VOLUME_MUTE,
            "media_play_pause" => VK_MEDIA_PLAY_PAUSE,
            "media_next" => VK_MEDIA_NEXT_TRACK,
            "media_prev" => VK_MEDIA_PREV_TRACK,
            other => {
                return Err(ToolError::InvalidArguments(format!("Unknown hardware action: {}", other)));
            }
        };

        unsafe {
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

            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }

        let summary = format!("Executed hardware setting control: '{}'", action);
        Ok(ToolOutput::with_data(summary, json!({ "action": action })))
    }
}
