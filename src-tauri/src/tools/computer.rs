//! Native Frame-Anchored Computer-Use Agent (CUA) Tool
//!
//! Provides serialized desktop actuation: mouse clicks, drags, text typing, key chords,
//! scrolling, and frame-anchored screenshots with unchanged-frame detection to eliminate
//! redundant model context token consumption.

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::native::screen_capture;
use crate::native::win32;
use async_trait::async_trait;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_HWHEEL,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN};

#[derive(Debug, Clone)]
struct FrameState {
    frame_id: String,
    hash: u64,
    width: i32,
    height: i32,
}

pub struct ComputerTool {
    serialized_queue: Arc<Mutex<()>>,
    last_frame: Arc<Mutex<Option<FrameState>>>,
    frame_counter: Arc<AtomicU64>,
}

impl Default for ComputerTool {
    fn default() -> Self {
        Self::new()
    }
}

impl ComputerTool {
    pub fn new() -> Self {
        Self {
            serialized_queue: Arc::new(Mutex::new(())),
            last_frame: Arc::new(Mutex::new(None)),
            frame_counter: Arc::new(AtomicU64::new(1)),
        }
    }

    /// Fast 64-bit FNV-1a hash over raw image bytes to detect unchanged frames
    fn compute_image_hash(bytes: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for byte in bytes {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }

    fn move_cursor_to(x: i32, y: i32) {
        unsafe {
            let _ = SetCursorPos(x, y);
        }
    }

    fn smooth_drag(from_x: i32, from_y: i32, to_x: i32, to_y: i32, steps: usize, step_delay_ms: u64) {
        Self::move_cursor_to(from_x, from_y);
        std::thread::sleep(Duration::from_millis(50));

        unsafe {
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        }
        std::thread::sleep(Duration::from_millis(50));

        let steps_f = steps.max(1) as f64;
        let dx = (to_x - from_x) as f64 / steps_f;
        let dy = (to_y - from_y) as f64 / steps_f;

        for i in 1..=steps {
            let curr_x = (from_x as f64 + dx * i as f64).round() as i32;
            let curr_y = (from_y as f64 + dy * i as f64).round() as i32;
            Self::move_cursor_to(curr_x, curr_y);
            std::thread::sleep(Duration::from_millis(step_delay_ms));
        }

        Self::move_cursor_to(to_x, to_y);
        std::thread::sleep(Duration::from_millis(50));

        unsafe {
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    /// Background non-warp click via Win32 message dispatch without stealing or moving the mouse cursor
    pub fn background_click(x: i32, y: i32) -> Result<(), String> {
        crate::native::overlay_events::emit_overlay_point(x, y, Some("background_click"));
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::Foundation::POINT;
            use windows::Win32::Graphics::Gdi::ScreenToClient;
            use windows::Win32::UI::WindowsAndMessaging::{
                PostMessageW, WindowFromPoint, WM_LBUTTONDOWN, WM_LBUTTONUP,
            };

            let pt = POINT { x, y };
            let hwnd = WindowFromPoint(pt);
            if hwnd.0.is_null() {
                return Err(format!("No window found at coordinates ({x}, {y})"));
            }

            let mut client_pt = pt;
            let _ = ScreenToClient(hwnd, &mut client_pt);
            let lparam = ((client_pt.y as u32) << 16) | ((client_pt.x as u32) & 0xFFFF);

            let _ = PostMessageW(
                hwnd,
                WM_LBUTTONDOWN,
                windows::Win32::Foundation::WPARAM(1), // MK_LBUTTON
                windows::Win32::Foundation::LPARAM(lparam as isize),
            );
            std::thread::sleep(Duration::from_millis(30));
            let _ = PostMessageW(
                hwnd,
                WM_LBUTTONUP,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(lparam as isize),
            );
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err("Background click is only supported on Windows".into())
        }
    }
}

#[async_trait]
impl Tool for ComputerTool {
    fn id(&self) -> &'static str {
        "computer"
    }

    fn name(&self) -> &'static str {
        "Computer Use (CUA)"
    }

    fn description(&self) -> &'static str {
        "Direct desktop perception and input actuation: capture screenshots with frame-ID anchoring, click coordinates, background non-warp click, drag, type text, send key shortcuts, scroll, or wait."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn requires_approval(&self, args: &serde_json::Value) -> bool {
        // Input actuation (clicks/typing/keys/drag) must not run
        // autonomously off the back of untrusted observations; only pure
        // observation actions (screenshot — privacy-gated separately — and
        // wait) are approval-free.
        let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
        !matches!(action, "screenshot" | "wait")
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["action"],
            "properties": {
                "action": {
                    "type": "string",
                    "enum": [
                        "screenshot",
                        "wait",
                        "left_click",
                        "right_click",
                        "double_click",
                        "triple_click",
                        "middle_click",
                        "background_click",
                        "left_click_drag",
                        "mouse_down",
                        "mouse_up",
                        "move_cursor",
                        "type",
                        "key",
                        "scroll"
                    ],
                    "description": "The desktop action to perform"
                },
                "coordinate": {
                    "type": "array",
                    "items": { "type": "integer" },
                    "minItems": 2,
                    "maxItems": 2,
                    "description": "[x, y] screen coordinates for click/move/drag destination"
                },
                "startCoordinate": {
                    "type": "array",
                    "items": { "type": "integer" },
                    "minItems": 2,
                    "maxItems": 2,
                    "description": "[x, y] origin coordinates for left_click_drag"
                },
                "text": {
                    "type": "string",
                    "description": "Text to type for 'type' action, or key combination string for 'key' action (e.g. 'ctrl+c', 'alt+tab', 'Enter', 'Escape')"
                },
                "duration": {
                    "type": "number",
                    "description": "Wait duration in seconds for 'wait' action (0.1 to 30.0)"
                },
                "scrollDirection": {
                    "type": "string",
                    "enum": ["up", "down", "left", "right"],
                    "description": "Direction to scroll for 'scroll' action"
                },
                "scrollAmount": {
                    "type": "integer",
                    "description": "Number of scroll ticks (default 3)"
                },
                "frameId": {
                    "type": "string",
                    "description": "Optional frame ID the action was planned against"
                },
                "coordinate_space": {
                    "type": "string",
                    "enum": ["normalized", "pixel"],
                    "description": "Coordinate space for [x, y] (default: 'normalized' [0, 1000] for Holo3.1-4B; 'pixel' is internal)"
                }
            }
        })
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        // Enforce serialized execution queue to prevent racing input events
        let _guard = self.serialized_queue.lock().await;

        let action_raw = arguments
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'action' parameter".into()))?;

        let action = match action_raw {
            "click" => "left_click",
            "rclick" | "context_click" => "right_click",
            "dblclick" => "double_click",
            "press_key" | "send_keys" => "key",
            "type_text" | "write" => "type",
            "capture" | "screen" => "screenshot",
            other => other,
        };

        let raw_coord = arguments
            .get("coordinate")
            .or_else(|| arguments.get("coords"))
            .or_else(|| arguments.get("point"))
            .and_then(|v| {
                if let Some(arr) = v.as_array() {
                    if arr.len() >= 2 {
                        // Checked conversion: `as i32` silently wrapped
                        // huge coordinates to unrelated screen locations.
                        let x = i32::try_from(arr[0].as_i64()?).ok()?;
                        let y = i32::try_from(arr[1].as_i64()?).ok()?;
                        return Some((x, y));
                    }
                }
                None
            })
            .or_else(|| {
                let x = i32::try_from(arguments.get("x").and_then(|v| v.as_i64())?).ok()?;
                let y = i32::try_from(arguments.get("y").and_then(|v| v.as_i64())?).ok()?;
                Some((x, y))
            });

        let bounds = virtual_desktop_bounds();
        let coord = raw_coord.map(|(x, y)| resolve_coordinate(x, y, &arguments, bounds));

        match action {
            "screenshot" => {
                crate::privacy::PrivacyGate::shared()
                    .check_access(&crate::privacy::ContextRequest::new(
                        crate::privacy::SignalType::ScreenCapture,
                        crate::privacy::PurposeTag::DirectTool,
                    ))
                    .map_err(|e| ToolError::PermissionDenied(format!("Screen capture blocked by privacy policy: {e}")))?;
                let (b64, len) = screen_capture::capture_screen_base64().map_err(ToolError::ExecutionFailed)?;
                let hash = Self::compute_image_hash(b64.as_bytes());

                let mut last_frame_guard = self.last_frame.lock().await;
                if let Some(ref prev) = *last_frame_guard {
                    if prev.hash == hash {
                        return Ok(ToolOutput::with_data(
                            format!(
                                "screen unchanged since previous frame (frameId: {}); screenshot omitted — keep using this frameId for coordinates",
                                prev.frame_id
                            ),
                            json!({
                                "frame_id": prev.frame_id,
                                "unchanged": true,
                                "width": prev.width,
                                "height": prev.height
                            }),
                        ));
                    }
                }

                let frame_idx = self.frame_counter.fetch_add(1, Ordering::Relaxed);
                let frame_id = format!("frame_{:x}_{}", hash & 0xffffffff, frame_idx);
                let (screen_w, screen_h) = unsafe {
                    (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
                };

                *last_frame_guard = Some(FrameState {
                    frame_id: frame_id.clone(),
                    hash,
                    width: screen_w,
                    height: screen_h,
                });

                let summary = format!("Screenshot captured (frameId: {}, {} KB)", frame_id, len / 1024);
                Ok(ToolOutput::with_payload_ref(
                    summary,
                    frame_id.clone(),
                    json!({
                        "frame_id": frame_id,
                        "base64_png": b64,
                        "width": screen_w,
                        "height": screen_h,
                        "bytes": len,
                        "unchanged": false
                    }),
                ))
            }

            "wait" => {
                let dur_secs = arguments
                    .get("duration")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.0)
                    .clamp(0.05, 30.0);

                tokio::time::sleep(Duration::from_millis((dur_secs * 1000.0) as u64)).await;
                Ok(ToolOutput::text(format!("Waited {:.2} seconds", dur_secs)))
            }

            "move_cursor" => {
                let (x, y) = coord.ok_or_else(|| {
                    ToolError::InvalidArguments("move_cursor requires 'coordinate: [x, y]'".into())
                })?;
                crate::native::overlay_events::emit_overlay_point(x, y, Some("move_cursor"));
                Self::move_cursor_to(x, y);
                Ok(ToolOutput::text(format!("Moved cursor to ({x}, {y})")))
            }

            "left_click" | "right_click" | "double_click" | "triple_click" | "middle_click" => {
                // Never click at the user's current cursor position: a
                // missing coordinate used to fall through and click wherever
                // the cursor happened to rest (possibly over Delete).
                let (x, y) = coord.ok_or_else(|| {
                    ToolError::InvalidArguments(format!(
                        "{action} requires 'coordinate: [x, y]' (implicit current-cursor clicks are refused)"
                    ))
                })?;
                crate::native::overlay_events::emit_overlay_point(x, y, Some(action));
                Self::move_cursor_to(x, y);
                tokio::time::sleep(Duration::from_millis(30)).await;

                match action {
                    "left_click" => unsafe {
                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    },
                    "right_click" => unsafe {
                        mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0);
                    },
                    "middle_click" => unsafe {
                        mouse_event(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_MIDDLEUP, 0, 0, 0, 0);
                    },
                    "double_click" => unsafe {
                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                        std::thread::sleep(Duration::from_millis(40));
                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    },
                    "triple_click" => unsafe {
                        for _ in 0..3 {
                            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                            std::thread::sleep(Duration::from_millis(30));
                        }
                    },
                    _ => {}
                }

                let target_str = format!(" at ({x}, {y})");
                Ok(ToolOutput::text(format!("Executed {action}{target_str}")))
            }

            "background_click" => {
                let (x, y) = coord.ok_or_else(|| {
                    ToolError::InvalidArguments("background_click requires 'coordinate: [x, y]'".into())
                })?;
                Self::background_click(x, y).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(format!("Dispatched non-warp background click at ({x}, {y}) without moving mouse cursor")))
            }

            "left_click_drag" => {
                let to_coord = coord.ok_or_else(|| {
                    ToolError::InvalidArguments("left_click_drag requires destination 'coordinate: [x, y]'".into())
                })?;

                let from_coord = arguments
                    .get("startCoordinate")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| {
                        if arr.len() >= 2 {
                            let sx = i32::try_from(arr[0].as_i64()?).ok()?;
                            let sy = i32::try_from(arr[1].as_i64()?).ok()?;
                            Some(resolve_coordinate(sx, sy, &arguments, bounds))
                        } else {
                            None
                        }
                    })
                    .ok_or_else(|| {
                        ToolError::InvalidArguments(
                            "left_click_drag requires 'startCoordinate: [x, y]' (missing start previously defaulted to a no-op drag reported as success)"
                                .into(),
                        )
                    })?;

                Self::smooth_drag(from_coord.0, from_coord.1, to_coord.0, to_coord.1, 15, 10);
                Ok(ToolOutput::text(format!(
                    "Dragged from ({}, {}) to ({}, {})",
                    from_coord.0, from_coord.1, to_coord.0, to_coord.1
                )))
            }

            "mouse_down" => {
                let button = arguments.get("text").and_then(|v| v.as_str()).unwrap_or("left");
                unsafe {
                    match button {
                        "right" => mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0),
                        "middle" => mouse_event(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0, 0),
                        _ => mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0),
                    }
                }
                Ok(ToolOutput::text(format!("Mouse button down: {button}")))
            }

            "mouse_up" => {
                let button = arguments.get("text").and_then(|v| v.as_str()).unwrap_or("left");
                unsafe {
                    match button {
                        "right" => mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0),
                        "middle" => mouse_event(MOUSEEVENTF_MIDDLEUP, 0, 0, 0, 0),
                        _ => mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0),
                    }
                }
                Ok(ToolOutput::text(format!("Mouse button up: {button}")))
            }

            "type" => {
                let text = arguments
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ToolError::InvalidArguments("'type' requires 'text'".into()))?;
                if text.is_empty() {
                    return Err(ToolError::InvalidArguments("'type' text must not be empty".into()));
                }
                // At ~8ms/char a huge payload blocks the serialized queue for
                // minutes and cannot be cancelled; long text belongs in a
                // paste path, not synthetic keystrokes.
                let char_count = text.chars().count();
                if char_count > 10_000 {
                    return Err(ToolError::InvalidArguments(format!(
                        "'type' text too long ({char_count} chars, max 10000)"
                    )));
                }

                if let Some((x, y)) = coord {
                    Self::move_cursor_to(x, y);
                    unsafe {
                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }

                // Send unicode keystrokes
                unsafe {
                    for (sent, ch) in text.encode_utf16().enumerate() {
                        if crate::cancel::cancelled() {
                            return Err(ToolError::ExecutionFailed(format!(
                                "Typing cancelled by user after {sent} of {char_count} characters"
                            )));
                        }
                        let input_down = INPUT {
                            r#type: INPUT_KEYBOARD,
                            Anonymous: INPUT_0 {
                                ki: KEYBDINPUT {
                                    wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(0),
                                    wScan: ch,
                                    dwFlags: KEYEVENTF_UNICODE,
                                    time: 0,
                                    dwExtraInfo: 0,
                                },
                            },
                        };
                        let input_up = INPUT {
                            r#type: INPUT_KEYBOARD,
                            Anonymous: INPUT_0 {
                                ki: KEYBDINPUT {
                                    wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(0),
                                    wScan: ch,
                                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                                    time: 0,
                                    dwExtraInfo: 0,
                                },
                            },
                        };
                        let inserted = SendInput(&[input_down, input_up], std::mem::size_of::<INPUT>() as i32);
                        if inserted != 2 {
                            return Err(ToolError::ExecutionFailed(format!(
                                "SendInput inserted {inserted}/2 events while typing; target may be elevated, locked, or hung"
                            )));
                        }
                        std::thread::sleep(Duration::from_millis(8));
                    }
                }

                Ok(ToolOutput::text(format!("Typed {} characters", char_count)))
            }

            "key" => {
                let combo = arguments
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ToolError::InvalidArguments("'key' requires 'text' with key combo".into()))?;

                win32::send_hotkey(combo).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(format!("Sent key shortcut: {combo}")))
            }

            "scroll" => {
                let direction = arguments
                    .get("scrollDirection")
                    .and_then(|v| v.as_str())
                    .unwrap_or("down");
                let amount_raw = arguments
                    .get("scrollAmount")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(3);
                if !(0..=100).contains(&amount_raw) {
                    return Err(ToolError::InvalidArguments(format!(
                        "'scrollAmount' out of range ({amount_raw}, expected 0..=100 ticks)"
                    )));
                }
                let amount = amount_raw as i32;

                if let Some((x, y)) = coord {
                    Self::move_cursor_to(x, y);
                    tokio::time::sleep(Duration::from_millis(30)).await;
                }

                let wheel_delta = 120 * amount; // amount bounded 0..=100 above, no overflow
                unsafe {
                    match direction {
                        "up" => mouse_event(MOUSEEVENTF_WHEEL, 0, 0, wheel_delta, 0),
                        "down" => mouse_event(MOUSEEVENTF_WHEEL, 0, 0, -wheel_delta, 0),
                        "right" => mouse_event(MOUSEEVENTF_HWHEEL, 0, 0, wheel_delta, 0),
                        "left" => mouse_event(MOUSEEVENTF_HWHEEL, 0, 0, -wheel_delta, 0),
                        _ => mouse_event(MOUSEEVENTF_WHEEL, 0, 0, -wheel_delta, 0),
                    }
                }

                Ok(ToolOutput::text(format!("Scrolled {direction} by {amount} ticks")))
            }

            other => Err(ToolError::InvalidArguments(format!("Unknown action: {other}"))),
        }
    }
}

/// Resolve `[x, y]` into virtual desktop physical pixels.
/// Defaults to Holo3.1-4B's `[0, 1000]` normalized space so a missing flag
/// never misplaces a click; raw pixel input requires explicit
/// `"coordinate_space": "pixel"` or `"normalized": false`.
pub fn resolve_coordinate(
    raw_x: i32,
    raw_y: i32,
    args: &serde_json::Value,
    bounds: (i32, i32, i32, i32),
) -> (i32, i32) {
    let explicit_pixel = args
        .get("coordinate_space")
        .and_then(|v| v.as_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("pixel"))
        || args.get("normalized").and_then(|v| v.as_bool()) == Some(false);
    if explicit_pixel {
        (raw_x, raw_y)
    } else {
        let (vl, vt, vw, vh) = bounds;
        crate::native::dpi::DpiCoordinateNormalizer::holo_to_virtual_desktop_pixel(
            raw_x as f64,
            raw_y as f64,
            vl,
            vt,
            vw,
            vh,
        )
    }
}

fn virtual_desktop_bounds() -> (i32, i32, i32, i32) {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
        };
        let vl = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vt = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw > 0 && vh > 0 {
            return (vl, vt, vw, vh);
        }
    }
    (0, 0, 1920, 1080)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_image_hash_consistency() {
        let b1 = b"test_screenshot_data_frame_1";
        let b2 = b"test_screenshot_data_frame_1";
        let b3 = b"test_screenshot_data_frame_2";

        assert_eq!(ComputerTool::compute_image_hash(b1), ComputerTool::compute_image_hash(b2));
        assert_ne!(ComputerTool::compute_image_hash(b1), ComputerTool::compute_image_hash(b3));
    }

    #[test]
    fn default_coordinate_space_is_holo_normalized_not_raw_pixels() {
        let dual_bounds = (-1920, 0, 3840, 1080);
        // Missing coordinate_space/normalized flag MUST normalize [0,1000]
        let mapped = resolve_coordinate(500, 500, &serde_json::json!({}), dual_bounds);
        assert!(mapped.0.abs() <= 1);
        assert!((mapped.1 - 540).abs() <= 1);

        // Explicit pixel mode is preserved for internal callers
        let raw = resolve_coordinate(
            500,
            500,
            &serde_json::json!({ "coordinate_space": "pixel" }),
            dual_bounds,
        );
        assert_eq!(raw, (500, 500));

        let raw_legacy = resolve_coordinate(
            500,
            500,
            &serde_json::json!({ "normalized": false }),
            dual_bounds,
        );
        assert_eq!(raw_legacy, (500, 500));
    }
}
