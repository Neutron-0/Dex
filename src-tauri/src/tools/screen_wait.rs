//! `wait_for_screen_change`: stop sleeping blindly after a click/launch.
//!
//! Plans used to do `click` → `sleep 2s` → `screenshot`, which is both slow
//! and racy. This read-only primitive fingerprints a coarse luminance grid of
//! the desktop (96x54 cells via `StretchBlt`, ~5k samples, no PNG encode) and
//! then:
//!
//! * `mode: "settle"` (default) — waits until the screen stops changing for
//!   `stable_ms`, so the next screenshot/verification sees a stable frame.
//! * `mode: "change"` — waits until the screen differs meaningfully from the
//!   signature captured when the tool was called (e.g. an async background
//!   update, a notification, a render that started after the click returned).
//!
//! Both modes are bounded by `timeout_ms` and observe cooperative
//! cancellation, so a cancel interrupts a long wait immediately.

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::native::screen_capture::{screen_signature, ScreenSignature};
use async_trait::async_trait;
use serde_json::json;
use std::time::{Duration, Instant};

const DEFAULT_TIMEOUT_MS: u64 = 5_000;
const MAX_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_STABLE_MS: u64 = 500;
const MAX_STABLE_MS: u64 = 3_000;
const POLL_INTERVAL_MS: u64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaitMode {
    Settle,
    Change,
}

impl WaitMode {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "settle" | "stable" | "idle" => Some(Self::Settle),
            "change" | "changed" | "differ" => Some(Self::Change),
            _ => None,
        }
    }
}

pub struct WaitForScreenChangeTool;

#[async_trait]
impl Tool for WaitForScreenChangeTool {
    fn id(&self) -> &'static str {
        "wait_for_screen_change"
    }

    fn name(&self) -> &'static str {
        "Wait For Screen Change"
    }

    fn description(&self) -> &'static str {
        "Wait (read-only) until the screen stops changing (mode=settle) or visibly changes (mode=change), instead of a fixed sleep. Poll screenshot/DOM after it returns."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Screen
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "mode": {
                    "type": "string",
                    "enum": ["settle", "change"],
                    "description": "'settle' (default) waits for a stable frame after an action; 'change' waits for a meaningful visual change from now"
                },
                "timeout_ms": {
                    "type": "integer",
                    "description": "Max wait in milliseconds (default 5000, max 30000)"
                },
                "stable_ms": {
                    "type": "integer",
                    "description": "settle mode: how long the screen must stay unchanged (default 500, max 3000)"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        // Same privacy class as take_screenshot: the fingerprint is a coarse
        // image of the user's desktop.
        crate::privacy::PrivacyGate::shared()
            .check_access(&crate::privacy::ContextRequest::new(
                crate::privacy::SignalType::ScreenCapture,
                crate::privacy::PurposeTag::DirectTool,
            ))
            .map_err(|e| {
                ToolError::PermissionDenied(format!("Screen capture blocked by privacy policy: {e}"))
            })?;

        let mode = match args.get("mode") {
            None | Some(serde_json::Value::Null) => WaitMode::Settle,
            Some(value) => {
                let raw = value.as_str().ok_or_else(|| {
                    ToolError::InvalidArguments("'mode' must be 'settle' or 'change'".into())
                })?;
                WaitMode::parse(raw).ok_or_else(|| {
                    ToolError::InvalidArguments(format!(
                        "Unknown mode '{raw}'; use 'settle' or 'change'"
                    ))
                })?
            }
        };

        let timeout_ms = parse_u64(&args, "timeout_ms", DEFAULT_TIMEOUT_MS)?.clamp(100, MAX_TIMEOUT_MS);
        let stable_ms = parse_u64(&args, "stable_ms", DEFAULT_STABLE_MS)?.clamp(100, MAX_STABLE_MS);

        let started = Instant::now();
        let deadline = started + Duration::from_millis(timeout_ms);
        let baseline = screen_signature()
            .map_err(|e| ToolError::ExecutionFailed(format!("Screen sampling failed: {e}")))?;

        let mut previous = baseline.clone();
        let mut last_change_at = Instant::now();
        let mut meaningful_changed: Option<usize> = None;

        loop {
            crate::cancel::check().map_err(|reason| {
                ToolError::ExecutionFailed(format!("wait_for_screen_change {reason}"))
            })?;

            tokio::time::sleep(Duration::from_millis(POLL_INTERVAL_MS)).await;

            let current = screen_signature()
                .map_err(|e| ToolError::ExecutionFailed(format!("Screen sampling failed: {e}")))?;

            if current.is_meaningful_change(&previous) {
                last_change_at = Instant::now();
                previous = current.clone();
                if mode == WaitMode::Change {
                    let cells = baseline.changed_cells(&current, 8);
                    meaningful_changed = Some(cells);
                }
                // In settle mode a new change restarts the stability window.
                continue;
            }

            previous = current;

            match mode {
                WaitMode::Change => {
                    if let Some(cells) = meaningful_changed {
                        let elapsed = started.elapsed().as_millis();
                        return Ok(ToolOutput::with_data(
                            format!("Screen changed after {elapsed}ms ({cells} of ~5184 cells)"),
                            json!({
                                "mode": "change",
                                "changed": true,
                                "elapsed_ms": elapsed,
                                "changed_cells": cells,
                            }),
                        ));
                    }
                }
                WaitMode::Settle => {
                    if last_change_at.elapsed() >= Duration::from_millis(stable_ms) {
                        let elapsed = started.elapsed().as_millis();
                        return Ok(ToolOutput::with_data(
                            format!("Screen stable for {stable_ms}ms (waited {elapsed}ms)"),
                            json!({
                                "mode": "settle",
                                "stable": true,
                                "elapsed_ms": elapsed,
                                "stable_ms": stable_ms,
                            }),
                        ));
                    }
                }
            }

            if Instant::now() >= deadline {
                let message = match mode {
                    WaitMode::Change => {
                        format!("Timed out after {timeout_ms}ms: no visual change detected")
                    }
                    WaitMode::Settle => {
                        let unstable = last_change_at.elapsed().as_millis();
                        format!(
                            "Timed out after {timeout_ms}ms: screen never settled (last change {unstable}ms ago)"
                        )
                    }
                };
                return Err(ToolError::ExecutionFailed(message));
            }
        }
    }
}

fn parse_u64(
    args: &serde_json::Value,
    key: &str,
    default: u64,
) -> Result<u64, ToolError> {
    match args.get(key) {
        None | Some(serde_json::Value::Null) => Ok(default),
        Some(value) => value.as_u64().ok_or_else(|| {
            ToolError::InvalidArguments(format!("'{key}' must be a non-negative integer"))
        }),
    }
}

impl ScreenSignature {
    /// Exposed for tests: build a signature from raw cell values.
    #[cfg(test)]
    fn from_cells(cells: Vec<u8>) -> Self {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for cell in &cells {
            hash ^= *cell as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Self { cells, hash }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_mode_parsing_is_strict() {
        assert_eq!(WaitMode::parse(""), Some(WaitMode::Settle));
        assert_eq!(WaitMode::parse("SETTLE"), Some(WaitMode::Settle));
        assert_eq!(WaitMode::parse("change"), Some(WaitMode::Change));
        assert_eq!(WaitMode::parse("explode"), None);
    }

    #[tokio::test]
    async fn invalid_arguments_are_rejected_before_sampling() {
        let tool = WaitForScreenChangeTool;
        assert!(tool.execute(json!({ "mode": "nonsense" })).await.is_err());
        assert!(tool
            .execute(json!({ "mode": 7, "timeout_ms": 100 }))
            .await
            .is_err());
        assert!(tool
            .execute(json!({ "timeout_ms": "soon" }))
            .await
            .is_err());
        assert!(tool
            .execute(json!({ "stable_ms": -5 }))
            .await
            .is_err());
    }

    #[test]
    fn meaningful_change_ignores_single_cell_noise() {
        let base = ScreenSignature::from_cells(vec![100; 96 * 54]);
        let mut noisy = base.cells.clone();
        noisy[42] = 120; // one caret/cursor cell
        let noisy = ScreenSignature::from_cells(noisy);
        assert!(noisy.changed_cells(&base, 8) >= 1);
        assert!(
            !base.is_meaningful_change(&noisy),
            "one changed cell must not count as a screen change"
        );

        let mut big = base.cells.clone();
        for (i, cell) in big.iter_mut().enumerate().take(96 * 54).skip(200) {
            if i % 3 == 0 {
                *cell = 200;
            }
        }
        let big = ScreenSignature::from_cells(big);
        assert!(base.is_meaningful_change(&big));
    }
}
