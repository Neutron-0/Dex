//! Proactive Assistance & Pet Presence Domain Types

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionSource {
    Timeline,
    CodingAgent,
    Execution,
    ContextEngine,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionUrgency {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProactiveSuggestion {
    pub id: String,
    pub title: String,
    pub description: String,
    pub source: SuggestionSource,
    pub action_goal: Option<String>,
    pub urgency: SuggestionUrgency,
    pub created_at_utc: String,
    pub ttl_seconds: u64,
}

impl ProactiveSuggestion {
    pub fn is_fresh(&self) -> bool {
        if let Ok(created) = chrono::DateTime::parse_from_rfc3339(&self.created_at_utc) {
            let now = chrono::Utc::now();
            let elapsed = now.signed_duration_since(created.with_timezone(&chrono::Utc)).num_seconds();
            elapsed >= 0 && (elapsed as u64) < self.ttl_seconds
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetPresenceState {
    pub mood: String, // idle, thinking, working, happy, celebrating, alert, sleeping
    pub speech_bubble: Option<String>,
    pub last_reaction_utc: String,
}

impl Default for PetPresenceState {
    fn default() -> Self {
        Self {
            mood: "idle".to_string(),
            speech_bubble: None,
            last_reaction_utc: chrono::Utc::now().to_rfc3339(),
        }
    }
}
