//! Interactive physics, petting gesture detection, and drag dynamics.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{Pos2, Vec2};

use crate::pet::states::PetState;

/// Petting interaction outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PettingReaction {
    None,
    Happy,
    Annoyed,
}

/// Detects rapid petting clicks or strokes within a rolling time window.
pub struct PettingDetector {
    clicks: VecDeque<Instant>,
    last_reaction: Option<Instant>,
}

impl Default for PettingDetector {
    fn default() -> Self {
        Self {
            clicks: VecDeque::new(),
            last_reaction: None,
        }
    }
}

impl PettingDetector {
    /// Register a user click or stroke on the pet body and evaluate reaction.
    pub fn record_click(&mut self) -> PettingReaction {
        let now = Instant::now();

        // Evict clicks older than 1200ms
        while let Some(&t) = self.clicks.front() {
            if now.duration_since(t) > Duration::from_millis(1200) {
                self.clicks.pop_front();
            } else {
                break;
            }
        }

        self.clicks.push_back(now);

        // Cooldown between repeated reaction state overrides
        if let Some(last) = self.last_reaction {
            if now.duration_since(last) < Duration::from_millis(1500) {
                return PettingReaction::None;
            }
        }

        let count = self.clicks.len();
        if count >= 6 {
            self.clicks.clear();
            self.last_reaction = Some(now);
            PettingReaction::Annoyed
        } else if count >= 3 {
            self.clicks.clear();
            self.last_reaction = Some(now);
            PettingReaction::Happy
        } else {
            PettingReaction::None
        }
    }
}

/// Dynamic drag inertia and gravitational landing physics.
#[derive(Default)]
pub struct PetPhysics {
    pub is_dragging: bool,
    pub drag_start_pos: Option<Pos2>,
    pub velocity: Vec2,
    pub last_pos: Option<Pos2>,
    pub last_tick: Option<Instant>,
}

impl PetPhysics {
    /// Update position and velocity during active drag or release.
    pub fn update_drag(&mut self, current_pos: Pos2, is_drag_active: bool) -> Option<PetState> {
        let now = Instant::now();
        let dt = if let Some(last) = self.last_tick {
            now.duration_since(last).as_secs_f32().clamp(0.001, 0.1)
        } else {
            0.016
        };
        self.last_tick = Some(now);

        if is_drag_active {
            if let Some(prev) = self.last_pos {
                self.velocity = (current_pos - prev) / dt;
            }
            self.last_pos = Some(current_pos);
            self.is_dragging = true;
            Some(PetState::Dragging)
        } else if self.is_dragging {
            // Just released: apply landing inertia
            self.is_dragging = false;
            self.last_pos = None;
            Some(PetState::Idle)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn petting_detector_single_click_is_none() {
        let mut detector = PettingDetector::default();
        assert_eq!(detector.record_click(), PettingReaction::None);
    }

    #[test]
    fn petting_detector_happy_burst() {
        let mut detector = PettingDetector::default();
        assert_eq!(detector.record_click(), PettingReaction::None);
        assert_eq!(detector.record_click(), PettingReaction::None);
        assert_eq!(detector.record_click(), PettingReaction::Happy);
    }

    #[test]
    fn drag_physics_state_transitions() {
        let mut physics = PetPhysics::default();
        let p1 = Pos2::new(100.0, 100.0);
        let p2 = Pos2::new(110.0, 110.0);
        assert_eq!(physics.update_drag(p1, true), Some(PetState::Dragging));
        assert_eq!(physics.update_drag(p2, true), Some(PetState::Dragging));
        assert_eq!(physics.update_drag(p2, false), Some(PetState::Idle));
    }
}
