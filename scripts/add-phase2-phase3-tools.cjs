// scripts/add-phase2-phase3-tools.cjs
const fs = require('fs');
const path = require('path');

const rootDir = path.resolve(__dirname, '..');

function writeFile(relPath, content) {
  const fullPath = path.join(rootDir, relPath);
  fs.mkdirSync(path.dirname(fullPath), { recursive: true });
  fs.writeFileSync(fullPath, content.trim() + '\n', 'utf8');
  console.log(`[phase2-3] Wrote ${relPath}`);
}

// 1. src-tauri/src/tools/windows.rs
const windowsTools = `//! Windows Management & Hardware Settings Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, SetWindowPos, ShowWindow, HWND_TOP, SM_CXSCREEN,
    SM_CYSCREEN, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SWP_SHOWWINDOW,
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
            let hwnd = GetForegroundWindow();
            if hwnd.0 == 0 {
                return Err(ToolError::ExecutionFailed("No active foreground window found".into()));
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
`;

writeFile('src-tauri/src/tools/windows.rs', windowsTools);

// 2. src-tauri/src/tools/text_edit.rs
const textEditTools = `//! Voice-Driven Precision Text & Code Manipulation Tool

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_A, VK_BACK,
    VK_CONTROL, VK_DELETE, VK_END, VK_HOME, VK_LEFT, VK_RIGHT, VK_SHIFT,
};

pub struct VoiceTextEditTool;

#[async_trait]
impl Tool for VoiceTextEditTool {
    fn id(&self) -> &'static str {
        "voice_text_edit"
    }

    fn name(&self) -> &'static str {
        "Voice Text Manipulation"
    }

    fn description(&self) -> &'static str {
        "Perform precision text navigation, word/sentence selection, deletion, or casing formatting."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Voice
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["operation"],
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": [
                        "select_all",
                        "select_line",
                        "select_word_left",
                        "select_word_right",
                        "delete_word_left",
                        "delete_line",
                        "go_to_start_of_line",
                        "go_to_end_of_line"
                    ],
                    "description": "The text editing operation to perform"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let op = args
            .get("operation")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'operation'".into()))?;

        unsafe {
            match op {
                "select_all" => {
                    // Ctrl + A
                    send_key_combo(&[VK_CONTROL, VK_A]);
                }
                "select_line" => {
                    // Home -> Shift + End
                    send_single_key(VK_HOME);
                    send_key_combo(&[VK_SHIFT, VK_END]);
                }
                "select_word_left" => {
                    // Ctrl + Shift + Left
                    send_key_combo(&[VK_CONTROL, VK_SHIFT, VK_LEFT]);
                }
                "select_word_right" => {
                    // Ctrl + Shift + Right
                    send_key_combo(&[VK_CONTROL, VK_SHIFT, VK_RIGHT]);
                }
                "delete_word_left" => {
                    // Ctrl + Backspace
                    send_key_combo(&[VK_CONTROL, VK_BACK]);
                }
                "delete_line" => {
                    // Home -> Shift + End -> Delete
                    send_single_key(VK_HOME);
                    send_key_combo(&[VK_SHIFT, VK_END]);
                    send_single_key(VK_DELETE);
                }
                "go_to_start_of_line" => {
                    send_single_key(VK_HOME);
                }
                "go_to_end_of_line" => {
                    send_single_key(VK_END);
                }
                other => {
                    return Err(ToolError::InvalidArguments(format!("Unsupported text operation: {}", other)));
                }
            }
        }

        let summary = format!("Executed voice text manipulation: '{}'", op);
        Ok(ToolOutput::with_data(summary, json!({ "operation": op })))
    }
}

unsafe fn send_single_key(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) {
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

unsafe fn send_key_combo(keys: &[windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY]) {
    let mut inputs = Vec::with_capacity(keys.len() * 2);

    // Key downs
    for &k in keys {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: k,
                    wScan: 0,
                    dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    // Key ups in reverse order
    for &k in keys.iter().rev() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: k,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
}
`;

writeFile('src-tauri/src/tools/text_edit.rs', textEditTools);

// 3. src-tauri/tests/uia_som_tools_tests.rs
const uiaSomTests = `//! Unit & Integration Tests for UIA, SOM, Windows, and Text Edit Tools

use dex_lib::tools::som::{ClickSomNumberTool, ShowSomNumbersTool};
use dex_lib::tools::text_edit::VoiceTextEditTool;
use dex_lib::tools::uia::{DumpWindowAccessibilityTreeTool, FindUiElementTool};
use dex_lib::tools::windows::{ControlHardwareSettingTool, SnapWindowTool};
use dex_lib::tools::Tool;
use serde_json::json;

#[tokio::test]
async fn test_som_tools_lifecycle() {
    let show_tool = ShowSomNumbersTool;
    assert_eq!(show_tool.id(), "show_som_numbers");

    let res = show_tool.execute(json!({})).await;
    assert!(res.is_ok(), "Show SOM numbers should execute cleanly: {:?}", res.err());

    let output = res.unwrap();
    assert!(output.summary.contains("Set-of-Mark numbered badges"));

    let click_tool = ClickSomNumberTool;
    assert_eq!(click_tool.id(), "click_som_number");

    // Click invalid badge -> should return descriptive error
    let click_res = click_tool.execute(json!({ "badge_number": 9999 })).await;
    assert!(click_res.is_err(), "Non-existent badge should return error");
}

#[tokio::test]
async fn test_uia_tools_inspection() {
    let dump_tool = DumpWindowAccessibilityTreeTool;
    assert_eq!(dump_tool.id(), "dump_window_accessibility_tree");

    let res = dump_tool.execute(json!({})).await;
    assert!(res.is_ok(), "Dump accessibility tree should succeed");

    let find_tool = FindUiElementTool;
    assert_eq!(find_tool.id(), "find_ui_element");

    let find_res = find_tool.execute(json!({ "query": "Window" })).await;
    assert!(find_res.is_ok());
}

#[tokio::test]
async fn test_snap_window_and_hardware_tools() {
    let snap_tool = SnapWindowTool;
    assert_eq!(snap_tool.id(), "snap_window");

    let res = snap_tool.execute(json!({ "position": "restore" })).await;
    assert!(res.is_ok(), "Snap restore should succeed");

    let hw_tool = ControlHardwareSettingTool;
    assert_eq!(hw_tool.id(), "control_hardware_setting");

    let hw_res = hw_tool.execute(json!({ "action": "volume_mute" })).await;
    assert!(hw_res.is_ok(), "Volume mute toggle should succeed");
}

#[tokio::test]
async fn test_voice_text_edit_tool() {
    let edit_tool = VoiceTextEditTool;
    assert_eq!(edit_tool.id(), "voice_text_edit");

    let res = edit_tool.execute(json!({ "operation": "go_to_end_of_line" })).await;
    assert!(res.is_ok(), "Go to end of line should execute cleanly");
}
`;

writeFile('src-tauri/tests/uia_som_tools_tests.rs', uiaSomTests);

console.log('[phase2-3] Tools and test suite generation complete.');
