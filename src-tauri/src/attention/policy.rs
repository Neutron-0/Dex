//! Attention Policy Engine
//!
//! Evaluates normalized ActivityItems against user AttentionMode, current DexAttentionState,
//! and per-category notification cooldowns to decide the appropriate interruption level.

use super::types::{
    AttentionDecision, AttentionMode, DecisionExplanation, DexAttentionState,
};
use crate::activity::{ActivityItem, ActivitySeverity, ActivityStatus};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct AttentionPolicy {
    cooldowns: Mutex<HashMap<String, Instant>>,
    default_cooldown: Duration,
}

impl AttentionPolicy {
    pub fn new(cooldown_ms: u64) -> Self {
        Self {
            cooldowns: Mutex::new(HashMap::new()),
            default_cooldown: Duration::from_millis(cooldown_ms),
        }
    }

    /// Evaluate an ActivityItem to produce an AttentionDecision and structured explanation.
    pub fn evaluate(
        &self,
        activity: &ActivityItem,
        mode: AttentionMode,
        current_state: DexAttentionState,
    ) -> (AttentionDecision, DecisionExplanation) {
        let now = Instant::now();
        let cooldown_key = format!("{:?}:{:?}", activity.source, activity.status);

        // Read-only cooldown check. The timestamp is stamped AFTER the
        // decision, only when Normal mode actually emits a notification —
        // stamping on every evaluation (including DND/Focused-suppressed
        // events) poisoned the next mode switch with a phantom cooldown.
        let is_in_cooldown = {
            let guard = self.cooldowns.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .get(&cooldown_key)
                .map(|last| now.duration_since(*last) < self.default_cooldown)
                .unwrap_or(false)
        };

        let (decision, reason) = match mode {
            // 1. Silent / Do Not Disturb: Interruption suppression
            AttentionMode::DoNotDisturb | AttentionMode::Silent => {
                if activity.severity == ActivitySeverity::Critical {
                    (
                        AttentionDecision::UrgentNotification {
                            title: activity.title.clone(),
                            message: activity.summary.clone(),
                        },
                        "Critical severity overrides DND".to_string(),
                    )
                } else if activity.status == ActivityStatus::WaitingApproval {
                    // Security note: Approval requirement is enforced by Execution Engine pausing.
                    // DND only silences sound/banners; pet and timeline still reflect alert state.
                    (
                        AttentionDecision::PetReaction {
                            expression: "alert".to_string(),
                        },
                        "Approval required; visual pet reaction only under DND".to_string(),
                    )
                } else {
                    (
                        AttentionDecision::ActivityOnly,
                        "Suppressed interruption under DND/Silent mode".to_string(),
                    )
                }
            }

            // 2. Focused Mode: Surface only failures and approvals
            AttentionMode::Focused => {
                if activity.status == ActivityStatus::WaitingApproval {
                    (
                        AttentionDecision::Notification {
                            title: activity.title.clone(),
                            message: activity.summary.clone(),
                        },
                        "Approval required in focused mode".to_string(),
                    )
                } else if activity.severity == ActivitySeverity::Error
                    || activity.severity == ActivitySeverity::Critical
                {
                    (
                        AttentionDecision::Notification {
                            title: activity.title.clone(),
                            message: activity.summary.clone(),
                        },
                        "Error notification in focused mode".to_string(),
                    )
                } else if activity.status == ActivityStatus::Completed {
                    (
                        AttentionDecision::PetReaction {
                            expression: "happy".to_string(),
                        },
                        "Task completed; visual pet celebration in focused mode".to_string(),
                    )
                } else {
                    (
                        AttentionDecision::ActivityOnly,
                        "Info/progress routed to timeline in focused mode".to_string(),
                    )
                }
            }

            // 3. Normal Mode: Adaptive notifications with cooldowns
            AttentionMode::Normal => {
                if activity.status == ActivityStatus::WaitingApproval {
                    (
                        AttentionDecision::Notification {
                            title: activity.title.clone(),
                            message: activity.summary.clone(),
                        },
                        "Human approval required".to_string(),
                    )
                } else if activity.status == ActivityStatus::Failed {
                    if is_in_cooldown {
                        (
                            AttentionDecision::PetReaction {
                                expression: "error".to_string(),
                            },
                            "Failure notification downgraded to pet reaction due to cooldown".to_string(),
                        )
                    } else {
                        (
                            AttentionDecision::Notification {
                                title: activity.title.clone(),
                                message: activity.summary.clone(),
                            },
                            "Failure notification".to_string(),
                        )
                    }
                } else if activity.status == ActivityStatus::Completed {
                    if is_in_cooldown {
                        (
                            AttentionDecision::PetReaction {
                                expression: "happy".to_string(),
                            },
                            "Completion notification downgraded to pet reaction due to cooldown".to_string(),
                        )
                    } else if current_state == DexAttentionState::Listening {
                        // User is mid-dictation: don't talk over them with a
                        // speech bubble; a pet reaction suffices.
                        (
                            AttentionDecision::PetReaction {
                                expression: "happy".to_string(),
                            },
                            "Completion while listening; pet reaction only".to_string(),
                        )
                    } else {
                        (
                            AttentionDecision::SpeechBubble {
                                text: activity.summary.clone(),
                            },
                            "Task completed; ambient speech bubble".to_string(),
                        )
                    }
                } else if activity.status == ActivityStatus::Started {
                    (
                        AttentionDecision::PetReaction {
                            expression: "thinking".to_string(),
                        },
                        "Task started; pet thinking expression".to_string(),
                    )
                } else {
                    (
                        AttentionDecision::ActivityOnly,
                        "Recorded to timeline without interruption".to_string(),
                    )
                }
            }
        };

        // Stamp cooldown only when Normal mode actually notified.
        if mode == AttentionMode::Normal
            && !is_in_cooldown
            && matches!(
                decision,
                AttentionDecision::Notification { .. } | AttentionDecision::SpeechBubble { .. }
            )
        {
            if let Ok(mut guard) = self.cooldowns.lock() {
                guard.insert(cooldown_key, now);
            }
        }

        let explanation = DecisionExplanation {
            activity_id: activity.id.clone(),
            chosen_action: decision.clone(),
            reason,
            mode_applied: mode,
            cooldown_active: is_in_cooldown,
            timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
        };

        (decision, explanation)
    }
}

impl Default for AttentionPolicy {
    fn default() -> Self {
        Self::new(5000) // 5s default cooldown
    }
}
