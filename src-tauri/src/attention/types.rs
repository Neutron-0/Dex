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

/// Decision chosen by the attention policy.
///
/// The wire shape is internally tagged (`{"type": "PetReaction", ...}`)
/// because that is exactly what the frontend union expects. The previous
/// externally tagged, snake_case encoding produced `{"pet_reaction": {...}}`
/// and the plain string `"no_action"`, so `chosen_action.type` was always
/// `undefined` in the diagnostics view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attention_decision_uses_the_frontend_union_shape() {
        // The frontend reads `chosen_action.type` — the wire shape must be
        // internally tagged with the PascalCase variant name.
        let pet = AttentionDecision::PetReaction {
            expression: "happy".into(),
        };
        let json = serde_json::to_value(&pet).expect("serialize");
        assert_eq!(json["type"], "PetReaction");
        assert_eq!(json["expression"], "happy");

        let none = serde_json::to_value(AttentionDecision::NoAction).expect("serialize");
        assert_eq!(none["type"], "NoAction");

        // Round-trip: the frontend type union is mirrored in Rust so a
        // deserialized decision keeps the same shape.
        let back: AttentionDecision = serde_json::from_value(json).expect("deserialize");
        assert_eq!(back, pet);
    }
}
