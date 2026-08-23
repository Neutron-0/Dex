//! Attention Subsystem Types

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DexAttentionState {
    #[default]
    Idle,
    Listening,
    Executing,
    WaitingForApproval,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AttentionMode {
    #[default]
    Normal,
    Focused,
    Silent,
    DoNotDisturb,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttentionDecision {
    NoAction,
    ActivityOnly,
    PetReaction { expression: String },
    SpeechBubble { text: String },
    Notification { title: String, message: String },
    Sound { sound_id: String },
    UrgentNotification { title: String, message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionExplanation {
    pub activity_id: String,
    pub chosen_action: AttentionDecision,
    pub reason: String,
    pub mode_applied: AttentionMode,
    pub cooldown_active: bool,
    pub timestamp_ms: u64,
}
