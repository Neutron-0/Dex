//! Voice-Driven Precision Text & Code Manipulation Tool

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
