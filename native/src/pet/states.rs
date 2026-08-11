//! Pet state definitions — what visual state the pet is in and who triggered it.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// All possible visual states of the pet character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PetState {
    /// Resting, gentle breathing + occasional blink.
    #[default]
    Idle,
    /// Reasoning / waiting for a model response.
    Thinking,
    /// Dex is listening for a voice command.
    Listening,
    /// Model actively streaming a response.
    Working,
    /// User just interacted; cheerful.
    Happy,
    /// Open/close mouth as if speaking.
    Speaking,
    /// Something went wrong.
    Error,
    /// Dozing off.
    Sleeping,
}

impl PetState {
    #[allow(dead_code)]
    pub const fn name(self) -> &'static str {
        match self {
            PetState::Idle => "idle",
            PetState::Thinking => "thinking",
            PetState::Listening => "listening",
            PetState::Working => "working",
            PetState::Happy => "happy",
            PetState::Speaking => "speaking",
            PetState::Error => "error",
            PetState::Sleeping => "sleeping",
        }
    }

    /// How long this state stays before falling back to idle, once no new
    /// event refreshes it. `None` = persists until overridden.
    pub const fn default_ttl(self) -> Option<Duration> {
        match self {
            PetState::Idle | PetState::Sleeping => None,
            PetState::Thinking => Some(Duration::from_secs(30)),
            PetState::Listening => None, // cleared explicitly when listening stops
            PetState::Working => Some(Duration::from_secs(60)),
            PetState::Happy => Some(Duration::from_secs(3)),
            PetState::Speaking => Some(Duration::from_secs(4)),
            PetState::Error => Some(Duration::from_secs(5)),
        }
    }

    /// Priority for tie-breaking in the state machine (lower = wins).
    /// System/error states outrank casual user/agent activity so momentary
    /// glitches always override cosmetic states.
    pub const fn priority(self) -> i32 {
        match self {
            PetState::Error => 1,
            PetState::Happy => 2,
            PetState::Listening => 3,
            PetState::Thinking => 5,
            PetState::Working => 8,
            PetState::Speaking => 12,
            PetState::Idle => 100,
            PetState::Sleeping => 200,
        }
    }
}

/// Where an event that pushes a state came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventSource {
    User,
    Agent,
    System,
}
