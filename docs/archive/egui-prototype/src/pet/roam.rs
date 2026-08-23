//! Autonomous desktop roaming engine allowing Dex to pace along the desktop baseline.

use std::time::{Duration, Instant};

use eframe::egui::{Pos2, Rect};

use crate::pet::states::PetState;

/// Roaming state machine.
pub enum RoamPhase {
    Inactive,
    Walking {
        target_x: f32,
        start_x: f32,
        start_time: Instant,
        duration: Duration,
    },
    Inspecting {
        until: Instant,
    },
}

/// Autonomous roamer managing idle walking trajectories along desktop boundaries.
pub struct RoamEngine {
    pub enabled: bool,
    pub phase: RoamPhase,
    pub last_active: Instant,
    pub idle_delay: Duration,
}

impl Default for RoamEngine {
    fn default() -> Self {
        Self {
            enabled: false,
            phase: RoamPhase::Inactive,
            last_active: Instant::now(),
            idle_delay: Duration::from_secs(35),
        }
    }
}

impl RoamEngine {
    /// Mark user interaction to reset idle timer and abort active roam.
    pub fn touch(&mut self) {
        self.last_active = Instant::now();
        self.phase = RoamPhase::Inactive;
    }

    /// Update roaming step and return position delta and desired PetState override if any.
    pub fn tick(&mut self, current_pos: Pos2, work_area: Rect, pet_width: f32) -> (Option<Pos2>, Option<PetState>) {
        if !self.enabled {
            return (None, None);
        }

        let now = Instant::now();

        match &self.phase {
            RoamPhase::Inactive => {
                if now.duration_since(self.last_active) >= self.idle_delay {
                    // Pick a random target X within the work area
                    let min_x = work_area.min.x + 20.0;
                    let max_x = (work_area.max.x - pet_width - 20.0).max(min_x + 50.0);
                    let span = max_x - min_x;
                    let target_x = min_x + ((now.elapsed().as_millis() * 137) % (span as u128)) as f32;

                    let distance = (target_x - current_pos.x).abs();
                    if distance > 40.0 {
                        let speed_px_per_sec = 30.0;
                        let duration = Duration::from_secs_f32(distance / speed_px_per_sec);

                        self.phase = RoamPhase::Walking {
                            target_x,
                            start_x: current_pos.x,
                            start_time: now,
                            duration,
                        };
                        return (None, Some(PetState::Walking));
                    } else {
                        self.last_active = now;
                    }
                }
                (None, None)
            }
            RoamPhase::Walking {
                target_x,
                start_x,
                start_time,
                duration,
            } => {
                let elapsed = now.duration_since(*start_time);
                if elapsed >= *duration {
                    let final_pos = Pos2::new(*target_x, current_pos.y);
                    self.phase = RoamPhase::Inspecting {
                        until: now + Duration::from_secs(4),
                    };
                    (Some(final_pos), Some(PetState::Idle))
                } else {
                    let progress = (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
                    // Smooth ease-in-out interpolation
                    let smooth_t = progress * progress * (3.0 - 2.0 * progress);
                    let new_x = start_x + (target_x - start_x) * smooth_t;
                    let new_pos = Pos2::new(new_x, current_pos.y);
                    (Some(new_pos), Some(PetState::Walking))
                }
            }
            RoamPhase::Inspecting { until } => {
                if now >= *until {
                    self.phase = RoamPhase::Inactive;
                    self.last_active = now;
                }
                (None, Some(PetState::Idle))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roam_engine_inactive_when_disabled() {
        let mut roamer = RoamEngine::default();
        roamer.enabled = false;
        let pos = Pos2::new(100.0, 100.0);
        let work_area = Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(1920.0, 1080.0));
        let (new_pos, st) = roamer.tick(pos, work_area, 120.0);
        assert!(new_pos.is_none());
        assert!(st.is_none());
    }

    #[test]
    fn roam_touch_resets_activity() {
        let mut roamer = RoamEngine::default();
        roamer.touch();
        assert!(matches!(roamer.phase, RoamPhase::Inactive));
    }
}
