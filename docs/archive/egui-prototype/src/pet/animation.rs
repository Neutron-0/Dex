//! Animation engine — frame timing, blinking, body bob, transitions.
//!
//! All animation values are computed from a monotonic clock so frames are
//! smooth regardless of when egui requests repaints. Request repaint at 60fps
//! from the app.

use std::time::{Duration, Instant};

use super::states::PetState;

/// Per-state animation characteristics.
pub struct StateAnimSpec {
    /// Speed multiplier for the motion cycle (1.0 = normal).
    pub speed: f32,
    /// Vertical bob amplitude in points.
    pub bob_amplitude: f32,
    /// Extra blink frequency multiplier (2.0 = blinks twice as often).
    pub blink_mult: f32,
}

impl StateAnimSpec {
    pub fn for_state(state: PetState) -> Self {
        match state {
            PetState::Idle => Self {
                speed: 1.0,
                bob_amplitude: 3.0,
                blink_mult: 1.0,
            },
            PetState::Thinking => Self {
                speed: 0.7,
                bob_amplitude: 2.0,
                blink_mult: 0.7,
            },
            PetState::Listening => Self {
                speed: 1.1,
                bob_amplitude: 2.5,
                blink_mult: 1.2,
            },
            PetState::Working => Self {
                speed: 1.6,
                bob_amplitude: 4.0,
                blink_mult: 1.8,
            },
            PetState::Happy => Self {
                speed: 1.9,
                bob_amplitude: 5.0,
                blink_mult: 1.5,
            },
            PetState::Annoyed => Self {
                speed: 2.2,
                bob_amplitude: 4.5,
                blink_mult: 2.0,
            },
            PetState::Dragging => Self {
                speed: 1.2,
                bob_amplitude: 6.0,
                blink_mult: 0.5,
            },
            PetState::Walking => Self {
                speed: 1.8,
                bob_amplitude: 4.0,
                blink_mult: 1.0,
            },
            PetState::Juggling => Self {
                speed: 2.0,
                bob_amplitude: 5.5,
                blink_mult: 1.5,
            },
            PetState::Speaking => Self {
                speed: 1.4,
                bob_amplitude: 3.5,
                blink_mult: 1.2,
            },
            PetState::Error => Self {
                speed: 1.0,
                bob_amplitude: 4.0,
                blink_mult: 0.8,
            },
            PetState::Sleeping => Self {
                speed: 0.4,
                bob_amplitude: 1.5,
                blink_mult: 0.0,
            },
        }
    }
}

/// Continuous animation state for the pet.
pub struct PetAnimation {
    start: Instant,
    /// Current active state (drives the anim spec).
    pub state: PetState,
    /// Next time to blink.
    next_blink: Instant,
    /// Whether the eyes are currently shut (mid-blink).
    pub blink_on: bool,
    /// Progress of the current state transition, 0..=1.
    pub transition_progress: f32,
    /// Where we are transitioning from (visual only).
    pub from_state: PetState,
    last_tick: Instant,
}

impl PetAnimation {
    pub fn new(state: PetState) -> Self {
        Self {
            start: Instant::now(),
            state,
            next_blink: Self::random_blink_delay(state),
            blink_on: false,
            transition_progress: 1.0,
            from_state: state,
            last_tick: Instant::now(),
        }
    }

    fn random_blink_delay(state: PetState) -> Instant {
        let spec = StateAnimSpec::for_state(state);
        let base = 3.0 + rand::random::<f32>() * 3.0;
        let secs = base / spec.blink_mult.max(0.05);
        Instant::now() + Duration::from_secs_f32(secs)
    }

    /// Advance animation state by elapsed real time.
    pub fn tick(&mut self) {
        let now = Instant::now();
        self.last_tick = now;

        // Handle blink timing.
        if now >= self.next_blink && !self.blink_on {
            self.blink_on = true;
            // Blink lasts 150ms.
            self.next_blink = now + Duration::from_millis(150);
        } else if self.blink_on && now >= self.next_blink {
            self.blink_on = false;
            self.next_blink = Self::random_blink_delay(self.state);
        }

        // Advance state-transition progress toward 1.0.
        if self.transition_progress < 1.0 {
            self.transition_progress = (self.transition_progress + 0.08).min(1.0);
        }
    }

    /// Called when the active state changes, to restart the transition animation.
    pub fn on_state_changed(&mut self, new_state: PetState) {
        if new_state != self.state {
            self.from_state = self.state;
            self.state = new_state;
            self.transition_progress = 0.0;
        }
    }

    /// Seconds since the animation started (drives sine waves).
    pub fn elapsed(&self) -> f32 {
        self.start.elapsed().as_secs_f32()
    }

    /// Current spec for the active state.
    pub fn spec(&self) -> StateAnimSpec {
        StateAnimSpec::for_state(self.state)
    }

    /// Normalized 0..1 sine phase for the body bob (or any periodic motion).
    pub fn bob_phase(&self) -> f32 {
        let t = self.elapsed() * self.spec().speed;
        (t * std::f32::consts::TAU).sin() * 0.5 + 0.5
    }

    /// Current vertical offset for the body in points.
    pub fn bob_offset(&self) -> f32 {
        (self.bob_phase() - 0.5) * 2.0 * self.spec().bob_amplitude
    }
}
