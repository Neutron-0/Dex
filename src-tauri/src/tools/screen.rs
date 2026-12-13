//! Screen Vision Tools

use async_trait::async_trait;
use serde_json::json;
use crate::native::screen_capture;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct TakeScreenshotTool;
#[async_trait]
impl Tool for TakeScreenshotTool {
    fn id(&self) -> &'static str { "take_screenshot" }
    fn name(&self) -> &'static str { "Take Screenshot" }
    fn description(&self) -> &'static str { "Capture full desktop screenshot to inspect what is visible on the user's screen." }
    fn category(&self) -> ToolCategory { ToolCategory::Screen }
    fn input_schema(&self) -> serde_json::Value {
        json!({ "type": "object", "properties": {} })
    }
    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        // Privacy gate: screenshots capture passwords, banking, messages.
        // The policy toggle (default off) must be honored here — Tier0
        // autonomous execution previously bypassed pin.shutter entirely.
        crate::privacy::PrivacyGate::shared()
            .check_access(&crate::privacy::ContextRequest::new(
                crate::privacy::SignalType::ScreenCapture,
                crate::privacy::PurposeTag::DirectTool,
            ))
            .map_err(|e| ToolError::PermissionDenied(format!("Screen capture blocked by privacy policy: {e}")))?;
        let (b64, len) = screen_capture::capture_screen_base64().map_err(ToolError::ExecutionFailed)?;
        let summary = format!("Screenshot captured ({} KB)", len / 1024);
        let ref_key = format!("screenshot_{}", chrono::Utc::now().timestamp_millis());
        Ok(ToolOutput::with_payload_ref(summary, ref_key, json!({ "base64_png": b64, "bytes": len })))
    }
}

pub struct TakeRegionScreenshotTool;

/// Hard pixel cap for region captures (matches screen_capture's internal
/// allocation bound; duplicated here for argument validation messages).
const MAX_REGION_PIXELS: i64 = 64_000_000;

fn parse_region(args: &serde_json::Value) -> Result<(i32, i32, i32, i32), ToolError> {
    let get_i64 = |key: &str| -> Result<i64, ToolError> {
        args.get(key)
            .and_then(|v| v.as_i64())
            .ok_or_else(|| ToolError::InvalidArguments(format!("Missing or non-integer '{key}'")))
    };
    let (x, y, width, height) = (get_i64("x")?, get_i64("y")?, get_i64("width")?, get_i64("height")?);
    if width <= 0 || height <= 0 {
        return Err(ToolError::InvalidArguments(format!(
            "'width' and 'height' must be positive (got {width}x{height})"
        )));
    }
    if width.saturating_mul(height) > MAX_REGION_PIXELS {
        return Err(ToolError::InvalidArguments(format!(
            "Region {width}x{height} exceeds the {MAX_REGION_PIXELS}-pixel cap"
        )));
    }
    let conv = |v: i64, key: &str| -> Result<i32, ToolError> {
        i32::try_from(v).map_err(|_| {
            ToolError::InvalidArguments(format!("'{key}' out of range: {v}"))
        })
    };
    Ok((conv(x, "x")?, conv(y, "y")?, conv(width, "width")?, conv(height, "height")?))
}

#[async_trait]
impl Tool for TakeRegionScreenshotTool {
    fn id(&self) -> &'static str {
        "take_region_screenshot"
    }
    fn name(&self) -> &'static str {
        "Take Region Screenshot"
    }
    fn description(&self) -> &'static str {
        "Capture a PNG screenshot of one screen region (x, y, width, height in virtual-screen pixels; negative origins allowed on multi-monitor setups). Cheaper and less privacy-invasive than a full-desktop capture for inspecting one window."
    }
    fn category(&self) -> ToolCategory {
        ToolCategory::Screen
    }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["x", "y", "width", "height"],
            "properties": {
                "x": { "type": "integer", "description": "Left edge in virtual-screen pixels (may be negative)" },
                "y": { "type": "integer", "description": "Top edge in virtual-screen pixels (may be negative)" },
                "width": { "type": "integer", "description": "Region width in pixels (positive, <= 64M pixels total)" },
                "height": { "type": "integer", "description": "Region height in pixels (positive, <= 64M pixels total)" }
            }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        // Validate arguments BEFORE the privacy gate so malformed calls
        // fail deterministically regardless of policy state.
        let (x, y, width, height) = parse_region(&args)?;

        crate::privacy::PrivacyGate::shared()
            .check_access(&crate::privacy::ContextRequest::new(
                crate::privacy::SignalType::ScreenCapture,
                crate::privacy::PurposeTag::DirectTool,
            ))
            .map_err(|e| ToolError::PermissionDenied(format!("Screen capture blocked by privacy policy: {e}")))?;

        let (b64, len) =
            screen_capture::capture_region_base64(x, y, width, height)
                .map_err(ToolError::ExecutionFailed)?;
        let summary = format!(
            "Region screenshot captured at ({x},{y}) {width}x{height} ({} KB)",
            len / 1024
        );
        let ref_key = format!("screenshot_region_{}", chrono::Utc::now().timestamp_millis());
        Ok(ToolOutput::with_payload_ref(
            summary,
            ref_key,
            json!({ "base64_png": b64, "bytes": len, "x": x, "y": y, "width": width, "height": height }),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_validation_rejects_bad_geometry() {
        assert!(parse_region(&json!({ "x": 0, "y": 0, "width": 10 })).is_err());
        assert!(parse_region(&json!({ "x": 0, "y": 0, "width": 0, "height": 10 })).is_err());
        assert!(parse_region(&json!({ "x": 0, "y": 0, "width": -5, "height": 10 })).is_err());
        assert!(parse_region(&json!({ "x": 0.5, "y": 0, "width": 10, "height": 10 })).is_err());
        assert!(parse_region(&json!({ "x": 0, "y": 0, "width": 100000, "height": 100000 })).is_err());
        assert!(parse_region(&json!({ "x": 9_999_999_999_i64, "y": 0, "width": 10, "height": 10 })).is_err());
        // Negative origin (secondary monitor) is valid.
        assert_eq!(
            parse_region(&json!({ "x": -1920, "y": 0, "width": 1920, "height": 1080 })).unwrap(),
            (-1920, 0, 1920, 1080)
        );
    }

    #[tokio::test]
    async fn bad_geometry_fails_before_privacy_gate() {
        let tool = TakeRegionScreenshotTool;
        let err = tool
            .execute(json!({ "x": 0, "y": 0, "width": 0, "height": 10 }))
            .await
            .expect_err("invalid geometry must be rejected");
        assert!(
            matches!(err, ToolError::InvalidArguments(_)),
            "expected InvalidArguments, got {err:?}"
        );
        // Valid geometry must not fail with InvalidArguments (it may be
        // privacy-denied or succeed depending on local policy).
        let valid = tool
            .execute(json!({ "x": 0, "y": 0, "width": 10, "height": 10 }))
            .await;
        if let Err(e) = valid {
            assert!(
                !matches!(e, ToolError::InvalidArguments(_)),
                "valid geometry must not be an argument error: {e:?}"
            );
        }
    }
}
