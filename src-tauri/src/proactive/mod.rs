//! Proactive Assistance & Desktop Pet Subsystem Root

pub mod engine;
pub mod types;

pub use engine::ProactiveEngine;
pub use types::{PetPresenceState, ProactiveSuggestion, SuggestionSource, SuggestionUrgency};
