//! Proactive Assistance & Pet Presence Reaction Engine

use super::types::{PetPresenceState, ProactiveSuggestion, SuggestionSource, SuggestionUrgency};
use crate::activity::{ActivityItem, ActivityStatus};
use crate::attention::AttentionMode;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

pub struct ProactiveEngine {
    suggestions: RwLock<Vec<ProactiveSuggestion>>,
    cooldowns: Mutex<HashMap<String, Instant>>,
    pet_state: RwLock<PetPresenceState>,
    cooldown_duration: Duration,
}

impl Default for ProactiveEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ProactiveEngine {
    pub fn new() -> Self {
        Self {
            suggestions: RwLock::new(Vec::new()),
            cooldowns: Mutex::new(HashMap::new()),
            pet_state: RwLock::new(PetPresenceState::default()),
            cooldown_duration: Duration::from_secs(60), // 60s cooldown per rule
        }
    }

    pub fn with_cooldown_secs(secs: u64) -> Self {
        Self {
            suggestions: RwLock::new(Vec::new()),
            cooldowns: Mutex::new(HashMap::new()),
            pet_state: RwLock::new(PetPresenceState::default()),
            cooldown_duration: Duration::from_secs(secs),
        }
    }

    /// Process normalized activity item to update pet mood and generate non-intrusive proactive suggestions
    pub fn process_activity(&self, item: &ActivityItem, mode: AttentionMode) {
        // 1. Update Pet Presence Reaction
        self.update_pet_reaction(item);

        // 2. Suppress suggestions under DND or Silent modes (unless urgent)
        if mode == AttentionMode::DoNotDisturb || mode == AttentionMode::Silent {
            return;
        }

        // 3. Evaluate Rule-based Proactive Suggestions
        match item.status {
            ActivityStatus::Completed => {
                self.trigger_suggestion(
                    "rule_task_summary",
                    "Review Completed Task",
                    "Task execution completed. Would you like to generate a brief summary or diff?",
                    SuggestionSource::Execution,
                    Some("Summarize the execution changes and results".to_string()),
                    SuggestionUrgency::Low,
                    120,
                );
            }
            ActivityStatus::Failed => {
                self.trigger_suggestion(
                    "rule_task_error",
                    "Troubleshoot Step Failure",
                    "A tool step failed during execution. Would you like to inspect diagnostics or retry?",
                    SuggestionSource::Execution,
                    Some("Explain the tool failure and suggest a resolution".to_string()),
                    SuggestionUrgency::Medium,
                    120,
                );
            }
            ActivityStatus::WaitingApproval => {
                self.trigger_suggestion(
                    "rule_approval_needed",
                    "Approval Required",
                    "An automated tool execution is waiting for your review and approval.",
                    SuggestionSource::Execution,
                    None,
                    SuggestionUrgency::High,
                    60,
                );
            }
            _ => {
                let summary_lower = item.summary.to_lowercase();
                if summary_lower.contains("waiting for user") || summary_lower.contains("prompt") {
                    self.trigger_suggestion(
                        "rule_agent_waiting",
                        "Coding Agent Waiting",
                        "Your coding agent has finished its step and is waiting for your next instructions.",
                        SuggestionSource::CodingAgent,
                        Some("Focus on coding agent terminal".to_string()),
                        SuggestionUrgency::Medium,
                        180,
                    );
                }
            }
        }
    }

    fn update_pet_reaction(&self, item: &ActivityItem) {
        let mut pet = self.pet_state.write().unwrap_or_else(|e| e.into_inner());
        pet.last_reaction_utc = Utc::now().to_rfc3339();

        match item.status {
            ActivityStatus::Completed => {
                pet.mood = "celebrating".to_string();
                pet.speech_bubble = Some("Task complete! Great job!".to_string());
            }
            ActivityStatus::Started | ActivityStatus::Progress => {
                pet.mood = "working".to_string();
                pet.speech_bubble = Some("Working on it...".to_string());
            }
            ActivityStatus::WaitingApproval => {
                pet.mood = "alert".to_string();
                pet.speech_bubble = Some("Action requires approval!".to_string());
            }
            ActivityStatus::Failed => {
                pet.mood = "thinking".to_string();
                pet.speech_bubble = Some("Uh oh, let's fix this.".to_string());
            }
            _ => {
                let summary_lower = item.summary.to_lowercase();
                if summary_lower.contains("waiting") {
                    pet.mood = "alert".to_string();
                    pet.speech_bubble = Some("Agent is waiting for you!".to_string());
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_suggestion(
        &self,
        rule_key: &str,
        title: &str,
        description: &str,
        source: SuggestionSource,
        action_goal: Option<String>,
        urgency: SuggestionUrgency,
        ttl_seconds: u64,
    ) {
        // Enforce Cooldown
        let mut cooldowns = self.cooldowns.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();

        if let Some(last_fired) = cooldowns.get(rule_key) {
            if now.duration_since(*last_fired) < self.cooldown_duration {
                return; // Cooldown active, suppress duplicate
            }
        }

        cooldowns.insert(rule_key.to_string(), now);

        // Store suggestion (bounded to 20 items)
        let mut suggestions = self.suggestions.write().unwrap_or_else(|e| e.into_inner());
        suggestions.retain(|s| s.is_fresh());

        let suggestion = ProactiveSuggestion {
            id: format!("sug_{}_{}", rule_key, Utc::now().timestamp_millis()),
            title: title.to_string(),
            description: description.to_string(),
            source,
            action_goal,
            urgency,
            created_at_utc: Utc::now().to_rfc3339(),
            ttl_seconds,
        };

        if suggestions.len() >= 20 {
            suggestions.remove(0);
        }
        suggestions.push(suggestion);
    }

    /// Retrieve all fresh proactive suggestions
    pub fn get_suggestions(&self) -> Vec<ProactiveSuggestion> {
        let mut suggestions = self.suggestions.write().unwrap_or_else(|e| e.into_inner());
        suggestions.retain(|s| s.is_fresh());
        suggestions.clone()
    }

    /// Dismiss a proactive suggestion
    pub fn dismiss_suggestion(&self, id: &str) -> bool {
        let mut suggestions = self.suggestions.write().unwrap_or_else(|e| e.into_inner());
        let init_len = suggestions.len();
        suggestions.retain(|s| s.id != id);
        suggestions.len() < init_len
    }

    /// Get current Pet Presence state
    pub fn get_pet_state(&self) -> PetPresenceState {
        self.pet_state.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Explicitly set pet mood
    pub fn set_pet_mood(&self, mood: &str) {
        let mut pet = self.pet_state.write().unwrap_or_else(|e| e.into_inner());
        pet.mood = mood.chars().take(32).collect();
        pet.last_reaction_utc = Utc::now().to_rfc3339();
    }

    /// Explicitly set pet speech bubble
    pub fn set_speech_bubble(&self, text: Option<String>) {
        let mut pet = self.pet_state.write().unwrap_or_else(|e| e.into_inner());
        pet.speech_bubble = text.map(|t| t.chars().take(200).collect());
        pet.last_reaction_utc = Utc::now().to_rfc3339();
    }
}
