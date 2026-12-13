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

/// Map an absolute virtual-screen point to SendInput's normalized
/// 0..=65535 coordinates. MOUSEEVENTF_ABSOLUTE spans the *whole virtual
/// desktop* (all monitors, possibly with a negative origin), so the
/// primary-screen metrics used previously clamped secondary-monitor
/// badges (negative coords) to the corner.
fn normalized_point(x: i32, y: i32, vx: i32, vy: i32, vw: i32, vh: i32) -> (i32, i32) {
    let norm = |v: i32, origin: i32, size: i32| {
        if size <= 0 {
            return 0;
        }
        let rel = (v - origin) as f64;
        (rel * 65535.0 / size as f64).round().clamp(0.0, 65535.0) as i32
    };
    (norm(x, vx, vw), norm(y, vy, vh))
}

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

        // Refuse stale overlays and foreground changes: the badge numbers
        // describe the window that was foreground when they were shown.
        let badge = get_global_som()
            .validate_click_target(badge_num)
            .map_err(ToolError::ExecutionFailed)?;

        // Normalize over the full virtual desktop (all monitors), not just
        // the primary screen.
        let (vx, vy, vw, vh) = crate::native::screen_capture::virtual_screen_rect();
        let (norm_x, norm_y) = normalized_point(badge.center_x, badge.center_y, vx, vy, vw, vh);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_spans_virtual_desktop_with_negative_origin() {
        // Two 1920x1080 monitors side by side, secondary on the left:
        // virtual origin (-1920, 0), size 3840x1080.
        let (vx, vy, vw, vh) = (-1920, 0, 3840, 1080);
        // Top-left corner of the left monitor.
        assert_eq!(normalized_point(-1920, 0, vx, vy, vw, vh), (0, 0));
        // Center of the right (primary) monitor.
        assert_eq!(normalized_point(960, 540, vx, vy, vw, vh), (49151, 32768));
        // Bottom-right corner clamps at the max.
        assert_eq!(normalized_point(1919, 1079, vx, vy, vw, vh), (65518, 65474));
        // Single monitor with zero origin still maps corners correctly.
        assert_eq!(normalized_point(0, 0, 0, 0, 1920, 1080), (0, 0));
        assert_eq!(normalized_point(1919, 1079, 0, 0, 1920, 1080), (65501, 65474));
        // Degenerate sizes never divide by zero.
        assert_eq!(normalized_point(10, 10, 0, 0, 0, 0), (0, 0));
    }

    #[test]
    fn click_requires_badge_number() {
        let tool = ClickSomNumberTool;
        // Missing/invalid badge args are rejected before any screen access.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let missing = rt.block_on(tool.execute(json!({})));
        assert!(missing.is_err());
        let overflow = rt.block_on(tool.execute(json!({ "badge_number": 4294967301_u64 })));
        assert!(overflow.is_err(), "overflowing badge numbers must be rejected");
    }
}
