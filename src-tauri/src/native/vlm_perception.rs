//! Dual-Path VLM Perception Engine
//!
//! Combines fast local UIA/SOM heuristics with real Vision-Language Model (VLM) grounding
//! for desktop canvases and non-standard applications (e.g. Spotify, Chrome, Electron).

use crate::engine::llm::LlmClient;
use crate::native::screen_capture;
use crate::native::som::SomOverlayMap;
use crate::native::uia::UiAutomationEngine;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GroundedElement {
    pub label: String,
    pub confidence: f32,
    pub screen_x: i32,
    pub screen_y: i32,
    pub width: u32,
    pub height: u32,
    pub source: GroundingSource,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum GroundingSource {
    UiAutomation,
    SetOfMarkGrid,
    LocalVisionModel,
    CloudVisionModel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenVisualSummary {
    pub active_window_title: String,
    pub detected_elements_count: usize,
    pub high_level_description: String,
    pub suggested_actions: Vec<String>,
}

/// Minimum VLM-reported confidence for a grounding to be actionable.
/// Below this the model is guessing; acting on a guess clicks arbitrary UI.
pub const MIN_VLM_CONFIDENCE: f32 = 0.60;

/// Dual-Path Perception Coordinator
#[derive(Clone, Default)]
pub struct VlmPerceptionEngine;

impl VlmPerceptionEngine {
    pub fn new() -> Self {
        Self
    }

    /// Resolve a natural language UI target ("the blue checkout button", "the search bar in Spotify")
    /// by querying fast local UIA tree first, then Set-of-Mark grid, then active Vision-Language Model grounding.
    pub async fn ground_element(&self, target_description: &str) -> Result<GroundedElement, String> {
        let desc_lower = target_description.to_lowercase();

        // 1. Path A: Windows UI Automation inspection (0ms latency)
        let elements = UiAutomationEngine::get_active_window_elements().unwrap_or_default();
        if let Some(el) = elements.iter().find(|e| {
            // Require a meaningful name (>=3 chars): 1-2 char names ("in",
            // "OK" fragments, single digits) substring-match almost any
            // description and win by enumeration order over the real target.
            let name_l = e.name.trim().to_ascii_lowercase();
            let name_match = name_l.len() >= 3 && desc_lower.contains(&name_l);
            let class_l = e.class_name.trim().to_ascii_lowercase();
            let class_match = class_l.len() >= 3 && desc_lower.contains(&class_l);
            name_match || class_match
        }) {
            let (center_x, center_y) = el.bounds.center();
            return Ok(GroundedElement {
                label: el.name.clone(),
                confidence: 0.98,
                screen_x: center_x,
                screen_y: center_y,
                width: el.bounds.width.max(0) as u32,
                height: el.bounds.height.max(0) as u32,
                source: GroundingSource::UiAutomation,
            });
        }

        // 2. Path B: Set-of-Mark Numbered Grid fallback
        let som = SomOverlayMap::new();
        let badges = som.generate_badges(&elements);
        if let Some(badge) = badges.iter().find(|b| {
            let name_l = b.name.trim().to_ascii_lowercase();
            (name_l.len() >= 3 && desc_lower.contains(&name_l))
                || desc_lower.contains(&format!("badge {}", b.number))
                || desc_lower.contains(&format!("number {}", b.number))
        }) {
            return Ok(GroundedElement {
                label: badge.name.clone(),
                confidence: 0.92,
                screen_x: badge.center_x,
                screen_y: badge.center_y,
                width: badge.bounds.width.max(0) as u32,
                height: badge.bounds.height.max(0) as u32,
                source: GroundingSource::SetOfMarkGrid,
            });
        }

        // 3. Path C: Real Vision-Language Model (VLM) Visual Grounding
        // Privacy gate + capture are BEST-EFFORT here: if the user disabled
        // screen capture or the desktop/session can't be captured (headless
        // CI, locked session), skip the VLM path and use the center fallback
        // below instead of failing the whole grounding call.
        let capture: Result<(String, usize, i32, i32, i32, i32), String> =
            crate::privacy::PrivacyGate::shared()
                .check_access(&crate::privacy::ContextRequest::new(
                    crate::privacy::SignalType::ScreenCapture,
                    crate::privacy::PurposeTag::AgentObservation,
                ))
                .map_err(|e| format!("Screen capture blocked by privacy policy: {e}"))
                .and_then(|()| {
                    screen_capture::capture_active_window_jpeg_base64()
                        .map_err(|e| format!("Failed to capture active window: {e}"))
                });
        let (b64_opt, win_left, win_top, win_width, win_height) = match capture {
            Ok((b64, _bytes, l, t, w, h)) => (Some(b64), l, t, w, h),
            Err(e) => {
                log::debug!(target: "vlm", "VLM capture unavailable, skipping cloud grounding: {e}");
                let sw = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN) };
                let sh = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN) };
                (None, 0, 0, sw.max(0), sh.max(0))
            }
        };

        if let Some(b64_jpeg) = &b64_opt {
            let llm = LlmClient::from_settings();
            if llm.is_configured() {
            let prompt = format!(
                "You are Dex's precise Visual Grounding engine on Windows desktop.\n\
                 Locate the exact center of the UI element described as: \"{}\".\n\
                 Respond ONLY with a JSON object in this format with NO markdown:\n\
                 {{\"found\": true, \"x\": <integer 0-1000 normalized x permille>, \"y\": <integer 0-1000 normalized y permille>, \"confidence\": 0.95}}\n\
                 If the element is not visible on screen, respond with: {{\"found\": false, \"confidence\": 0.0}}",
                target_description
            );

            if let Ok(resp) = llm.complete_vision(&prompt, b64_jpeg).await {
                let trimmed = resp.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) {
                    // Explicit found:false, missing coordinates, or a
                    // low-confidence guess all mean "not grounded" — never
                    // substitute a center/default point.
                    let coords = (v.get("x").and_then(|x| x.as_f64()), v.get("y").and_then(|y| y.as_f64()));
                    let conf = v.get("confidence").and_then(|c| c.as_f64()).unwrap_or(0.0) as f32;
                    if v.get("found").and_then(|f| f.as_bool()).unwrap_or(false)
                        && conf >= MIN_VLM_CONFIDENCE
                    {
                      if let (Some(raw_x), Some(raw_y)) = coords {
                        let norm_x = raw_x.clamp(0.0, 1000.0);
                        let norm_y = raw_y.clamp(0.0, 1000.0);

                        let screen_x = win_left + ((norm_x * win_width as f64) / 1000.0).round() as i32;
                        let screen_y = win_top + ((norm_y * win_height as f64) / 1000.0).round() as i32;

                        return Ok(GroundedElement {
                            label: target_description.to_string(),
                            confidence: conf,
                            screen_x,
                            screen_y,
                            width: 60,
                            height: 30,
                            source: GroundingSource::CloudVisionModel,
                        });
                      }
                    }
                }
            }
        }
        }

        // FAIL CLOSED: no UIA/SOM/VLM match. Previously this returned the
        // active-window CENTER with confidence 0.50, and callers clicked it —
        // the center of a dialog is often Delete/Submit/OK. Refuse instead;
        // the caller must re-observe or ask the user for a better target.
        Err(format!(
            "Element '{target_description}' not grounded (no UIA/SOM/VLM match); refusing window-center fallback"
        ))
    }

    /// Provide visual description and context awareness of current screen
    pub async fn describe_screen(&self) -> ScreenVisualSummary {
        let elements = UiAutomationEngine::get_active_window_elements().unwrap_or_default();
        let som = SomOverlayMap::new();
        let badges = som.generate_badges(&elements);

        let mut desc = format!(
            "Desktop with {} interactable UI elements and {} visual Set-of-Mark targets",
            elements.len(),
            badges.len()
        );

        let screen_allowed = crate::privacy::PrivacyGate::shared()
            .check_access(&crate::privacy::ContextRequest::new(
                crate::privacy::SignalType::ScreenCapture,
                crate::privacy::PurposeTag::AgentObservation,
            ))
            .is_ok();
        if screen_allowed {
            if let Ok((b64_jpeg, _, _, _, _, _)) = screen_capture::capture_active_window_jpeg_base64() {
            let llm = LlmClient::from_settings();
            if llm.is_configured() {
                let prompt = "Provide a concise 1-2 sentence description of what application and content is currently visible on this desktop screen.";
                if let Ok(summary) = llm.complete_vision(prompt, &b64_jpeg).await {
                    let clean = summary.trim().to_string();
                    if !clean.is_empty() {
                        desc = clean;
                    }
                }
            }
            }
        }

        ScreenVisualSummary {
            // Real foreground title when available; never a fabricated label.
            active_window_title: crate::native::win32::foreground_window()
                .map(|b| if b.title.is_empty() { b.process_name } else { b.title })
                .unwrap_or_else(|| "Unknown window".to_string()),
            detected_elements_count: elements.len() + badges.len(),
            high_level_description: desc,
            suggested_actions: vec![
                "Click interactive buttons".to_string(),
                "Focus input fields".to_string(),
                "Dictate code or text".to_string(),
            ],
        }
    }
}
