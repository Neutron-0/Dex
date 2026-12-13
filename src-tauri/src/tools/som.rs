//! Set-of-Mark (SOM) Visual Grid Tools
//!
//! Generates numbered badges over interactive UI elements and performs
//! DPI-aware coordinate mouse clicks based on spoken badge numbers.

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::native::som::SomOverlayMap;
use crate::native::uia::UiAutomationEngine;
use async_trait::async_trait;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

static SOM_INSTANCE: std::sync::OnceLock<SomOverlayMap> = std::sync::OnceLock::new();

pub fn get_global_som() -> &'static SomOverlayMap {
    SOM_INSTANCE.get_or_init(SomOverlayMap::new)
}

pub struct ShowSomNumbersTool;

#[async_trait]
impl Tool for ShowSomNumbersTool {
    fn id(&self) -> &'static str {
        "show_som_numbers"
    }

    fn name(&self) -> &'static str {
        "Show Set-of-Mark Numbers"
    }

    fn description(&self) -> &'static str {
        "Overlay numbered badges over all interactive screen controls for hands-free spoken clicking."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Screen
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({ "type": "object" })
    }

    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let elements = UiAutomationEngine::get_active_window_elements()
            .map_err(ToolError::ExecutionFailed)?;

        let badges = get_global_som().generate_badges(&elements);

        // Show the badges visually as well as returning them as data —
        // without this the overlay window stayed empty ("show numbers"
        // appeared to do nothing).
        crate::native::overlay_events::emit_overlay_badges(&badges);

        let summary = format!(
            "Generated {} Set-of-Mark numbered badges on screen. Speak 'Click <number>' to actuate.",
            badges.len()
        );

        Ok(ToolOutput::with_data(summary, json!({ "badges": badges })))
    }
}

pub struct ClickSomNumberTool;

#[async_trait]
impl Tool for ClickSomNumberTool {
    fn id(&self) -> &'static str {
        "click_som_number"
    }

    fn name(&self) -> &'static str {
        "Click Set-of-Mark Number"
    }

    fn description(&self) -> &'static str {
        "Click the exact pixel center of a numbered Set-of-Mark badge on screen."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Screen
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["badge_number"],
            "properties": {
                "badge_number": {
                    "type": "integer",
                    "description": "The numeric label displayed on the target element (e.g. 14)"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        // A SOM-badge click is the same physical click as ComputerTool
        // left_click (which requires approval); it must not be a weaker door.
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let badge_raw = args
            .get("badge_number")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'badge_number'".into()))?;
        // Reject overflow instead of wrapping (4294967301 as u32 == badge 5).
        let badge_num = u32::try_from(badge_raw).map_err(|_| {
            ToolError::InvalidArguments(format!("'badge_number' out of range: {badge_raw}"))
        })?;

        let badge = get_global_som()
            .get_badge_target(badge_num)
            .ok_or_else(|| ToolError::ExecutionFailed(format!("Badge number {} not found on screen", badge_num)))?;

        // Dynamically query actual screen resolution instead of hardcoding 1920x1080
        let (screen_w, screen_h) = unsafe {
            let cx = GetSystemMetrics(SM_CXSCREEN);
            let cy = GetSystemMetrics(SM_CYSCREEN);
            (
                if cx > 0 { cx as f64 } else { 1920.0 },
                if cy > 0 { cy as f64 } else { 1080.0 },
            )
        };

        // Calculate Win32 normalized absolute coordinates (0..65535), clamped:
        // a badge on a secondary monitor can exceed the primary metrics.
        let norm_x = ((badge.center_x as f64 * 65535.0) / screen_w).round().clamp(0.0, 65535.0) as i32;
        let norm_y = ((badge.center_y as f64 * 65535.0) / screen_h).round().clamp(0.0, 65535.0) as i32;

        unsafe {
            let inputs = [
                INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: norm_x,
                            dy: norm_y,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: norm_x,
                            dy: norm_y,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_LEFTDOWN,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx: norm_x,
                            dy: norm_y,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_LEFTUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];

            let inserted = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
            if inserted != 3 {
                return Err(ToolError::ExecutionFailed(format!(
                    "SendInput inserted {inserted}/3 events for badge #{}; target may be elevated or hung",
                    badge.number
                )));
            }
        }

        let summary = format!(
            "Clicked Badge #{} ('{}') at pixel coordinates ({}, {})",
            badge.number, badge.name, badge.center_x, badge.center_y
        );

        Ok(ToolOutput::with_data(summary, json!({ "badge": badge })))
    }
}
