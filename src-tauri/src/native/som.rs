//! Set-of-Mark (SOM) Numbered Badge Model & Visual Overlay
//!
//! Overlays unique sequential numbered labels (1..N) over interactive UI elements,
//! enabling zero-touch hands-free spoken clicking ("Click 14").

use super::uia::{UiControlType, UiElementInfo, UiElementRect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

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
}

impl SomOverlayMap {
    pub fn new() -> Self {
        Self {
            badges: Mutex::new(HashMap::new()),
        }
    }

    /// Generate sequential Set-of-Mark numbered badges from extracted UI elements
    pub fn generate_badges(&self, elements: &[UiElementInfo]) -> Vec<SomBadge> {
        let mut badges_guard = self.badges.lock().unwrap_or_else(|e| e.into_inner());
        badges_guard.clear();

        let mut result = Vec::new();
        let mut count = 1u32;

        for el in elements {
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

        result
    }

    /// Retrieve target click coordinates for a given Set-of-Mark badge number
    pub fn get_badge_target(&self, badge_number: u32) -> Option<SomBadge> {
        let guard = self.badges.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&badge_number).cloned()
    }

    pub fn clear(&self) {
        let mut guard = self.badges.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }
}
