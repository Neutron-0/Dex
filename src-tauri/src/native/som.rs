//! Set-of-Mark (SOM) Numbered Badge Model & Visual Overlay
//!
//! Overlays unique sequential numbered labels (1..N) over interactive UI elements,
//! enabling zero-touch hands-free spoken clicking ("Click 14").

use super::uia::{UiControlType, UiElementInfo, UiElementRect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a badge generation may be clicked after it was shown. Spoken
/// "show numbers" → "click N" flows are usually seconds apart; a much older
/// overlay almost certainly describes a UI that has since changed.
pub const SOM_MAX_BADGE_AGE: Duration = Duration::from_secs(120);

/// Maximum badges per generation. Dense UIA trees (IDEs, browsers) can
/// enumerate thousands of elements; numbering all of them floods the
/// overlay DOM and the tool payload for no usable benefit.
pub const SOM_MAX_BADGES: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SomBadge {
    pub number: u32,
    pub element_id: String,
    pub name: String,
    pub control_type: UiControlType,
    pub bounds: UiElementRect,
    pub center_x: i32,
    pub center_y: i32,
}

#[derive(Default)]
pub struct SomOverlayMap {
    badges: Mutex<HashMap<u32, SomBadge>>,
    /// Foreground HWND + instant when the current badges were generated.
    /// Clicks verify both: the user may have switched windows (or the
    /// overlay is simply old) since the numbers were shown.
    generation: Mutex<Option<(isize, Instant)>>,
}

/// Pure staleness/foreground decision for a badge click. Split out so the
/// policy is unit-testable without a real desktop focus state.
fn check_generation(
    generation: Option<(isize, Instant)>,
    foreground_hwnd: Option<isize>,
    now: Instant,
) -> Result<(), String> {
    let Some((hwnd, at)) = generation else {
        return Err(
            "No SOM badges have been generated yet; say 'show numbers' first".to_string(),
        );
    };
    if now.duration_since(at) > SOM_MAX_BADGE_AGE {
        return Err(
            "SOM badges are stale (shown over 120s ago); say 'show numbers' again".to_string(),
        );
    }
    match foreground_hwnd {
        Some(fg) if fg == hwnd => Ok(()),
        Some(_) => Err(
            "Foreground window changed since the badges were shown; say 'show numbers' again"
                .to_string(),
        ),
        None => Err("No foreground window; cannot verify SOM badge target".to_string()),
    }
}

impl SomOverlayMap {
    pub fn new() -> Self {
        Self {
            badges: Mutex::new(HashMap::new()),
            generation: Mutex::new(None),
        }
    }

    /// Generate sequential Set-of-Mark numbered badges from extracted UI elements
    pub fn generate_badges(&self, elements: &[UiElementInfo]) -> Vec<SomBadge> {
        let mut badges_guard = self.badges.lock().unwrap_or_else(|e| e.into_inner());
        badges_guard.clear();

        let mut result = Vec::new();
        let mut count = 1u32;

        for el in elements {
            if result.len() >= SOM_MAX_BADGES {
                break;
            }
            // Filter out root containers with huge dimensions
            if el.bounds.width > 2400 && el.bounds.height > 1400 {
                continue;
            }

            let (cx, cy) = el.bounds.center();
            let badge = SomBadge {
                number: count,
                element_id: el.id.clone(),
                name: if el.name.is_empty() { format!("{:?}", el.control_type) } else { el.name.clone() },
                control_type: el.control_type.clone(),
                bounds: el.bounds.clone(),
                center_x: cx,
                center_y: cy,
            };

            badges_guard.insert(count, badge.clone());
            result.push(badge);
            count += 1;
        }

        // Stamp this generation with the foreground window it describes so
        // a later click can refuse if focus has since moved elsewhere.
        let stamp = super::win32::foreground_window().map(|fg| (fg.hwnd, Instant::now()));
        *self.generation.lock().unwrap_or_else(|e| e.into_inner()) = stamp;

        result
    }

    /// Retrieve target click coordinates for a given Set-of-Mark badge number
    pub fn get_badge_target(&self, badge_number: u32) -> Option<SomBadge> {
        let guard = self.badges.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&badge_number).cloned()
    }

    /// Like `get_badge_target`, but refuses when the generation is stale or
    /// the foreground window no longer matches the window the badges were
    /// generated for — clicking would land on the wrong element.
    pub fn validate_click_target(&self, badge_number: u32) -> Result<SomBadge, String> {
        let badge = self
            .get_badge_target(badge_number)
            .ok_or_else(|| format!("Badge number {badge_number} not found on screen"))?;
        let generation = *self.generation.lock().unwrap_or_else(|e| e.into_inner());
        let foreground = super::win32::foreground_window().map(|fg| fg.hwnd);
        check_generation(generation, foreground, Instant::now())?;
        Ok(badge)
    }

    pub fn clear(&self) {
        let mut guard = self.badges.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
        *self.generation.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_checks_cover_missing_stale_and_focus_drift() {
        let now = Instant::now();
        let fresh = Some((42, now));

        // No generation recorded.
        assert!(check_generation(None, Some(42), now).is_err());
        // Matching foreground, fresh.
        assert!(check_generation(fresh, Some(42), now).is_ok());
        // Foreground moved to another window.
        let drift = check_generation(fresh, Some(7), now).unwrap_err();
        assert!(drift.contains("Foreground window changed"), "{drift}");
        // No foreground window at all.
        assert!(check_generation(fresh, None, now).is_err());
        // Stale generation (older than the max badge age).
        let stale = Some((42, now - SOM_MAX_BADGE_AGE - Duration::from_secs(1)));
        let err = check_generation(stale, Some(42), now).unwrap_err();
        assert!(err.contains("stale"), "{err}");
        // Just inside the age budget still passes.
        let boundary = Some((42, now - SOM_MAX_BADGE_AGE + Duration::from_secs(1)));
        assert!(check_generation(boundary, Some(42), now).is_ok());
    }
}
