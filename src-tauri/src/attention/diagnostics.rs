//! Developer Attention Diagnostics
//!
//! Exposes non-sensitive subsystem telemetry (processed counts, suppressed counts,
//! decision log, and current attention state) for developers.

use super::types::{AttentionMode, DecisionExplanation, DexAttentionState};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiagnosticSnapshot {
    pub total_activities_processed: u64,
    pub total_notifications_suppressed: u64,
    pub current_state: DexAttentionState,
    pub current_mode: AttentionMode,
    pub recent_decisions: Vec<DecisionExplanation>,
}

pub struct AttentionDiagnostics {
    total_processed: RwLock<u64>,
    total_suppressed: RwLock<u64>,
    current_state: RwLock<DexAttentionState>,
    current_mode: RwLock<AttentionMode>,
    recent_decisions: RwLock<VecDeque<DecisionExplanation>>,
    max_history: usize,
}

impl AttentionDiagnostics {
    pub fn new(max_history: usize) -> Self {
        Self {
            total_processed: RwLock::new(0),
            total_suppressed: RwLock::new(0),
            current_state: RwLock::new(DexAttentionState::Idle),
            current_mode: RwLock::new(AttentionMode::Normal),
            recent_decisions: RwLock::new(VecDeque::new()),
            max_history,
        }
    }

    pub fn record_decision(&self, explanation: DecisionExplanation, was_suppressed: bool) {
        if let Ok(mut count) = self.total_processed.write() {
            *count += 1;
        }
        if was_suppressed {
            if let Ok(mut supp) = self.total_suppressed.write() {
                *supp += 1;
            }
        }
        if let Ok(mut history) = self.recent_decisions.write() {
            history.push_front(explanation);
            while history.len() > self.max_history {
                history.pop_back();
            }
        }
    }

    pub fn set_state(&self, state: DexAttentionState) {
        if let Ok(mut s) = self.current_state.write() {
            *s = state;
        }
    }

    pub fn set_mode(&self, mode: AttentionMode) {
        if let Ok(mut m) = self.current_mode.write() {
            *m = mode;
        }
    }

    pub fn get_snapshot(&self) -> DiagnosticSnapshot {
        let total_processed = match self.total_processed.read() {
            Ok(guard) => *guard,
            Err(_) => 0,
        };
        let total_suppressed = match self.total_suppressed.read() {
            Ok(guard) => *guard,
            Err(_) => 0,
        };
        let current_state = match self.current_state.read() {
            Ok(guard) => *guard,
            Err(_) => DexAttentionState::Idle,
        };
        let current_mode = match self.current_mode.read() {
            Ok(guard) => *guard,
            Err(_) => AttentionMode::Normal,
        };
        let recent_decisions = self
            .recent_decisions
            .read()
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default();

        DiagnosticSnapshot {
            total_activities_processed: total_processed,
            total_notifications_suppressed: total_suppressed,
            current_state,
            current_mode,
            recent_decisions,
        }
    }
}

impl Default for AttentionDiagnostics {
    fn default() -> Self {
        Self::new(50)
    }
}
