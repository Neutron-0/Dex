//! External Agent State Resolver
//!
//! Pure, deterministic interpreter that evaluates collected Evidence items,
//! filters out expired/stale evidence, and resolves current AgentStatus with confidence.

use super::types::{AgentState, AgentStatus, Evidence};
use chrono::Utc;

pub struct AgentStateResolver;

impl AgentStateResolver {
    /// Interpret evidence into a resolved AgentStatus with confidence.
    pub fn resolve(evidence_list: &[Evidence]) -> AgentStatus {
        let now = Utc::now();

        // 1. Filter out expired/stale evidence
        let active_evidence: Vec<&Evidence> = evidence_list
            .iter()
            .filter(|e| !e.is_stale(now))
            .collect();

        if active_evidence.is_empty() {
            return AgentStatus {
                state: AgentState::Idle,
                confidence: 0.0,
                last_evidence: None,
            };
        }

        // Find most recent evidence item
        let last_ev = active_evidence
            .iter()
            .max_by_key(|e| e.observed_at)
            .cloned()
            .cloned();

        // 2. Evaluate explicit state markers in order of precedence:
        // A. Completion marker (highest precedence)
        for ev in &active_evidence {
            let desc = ev.description.to_lowercase();
            if desc.contains("completed") || desc.contains("done") || desc.contains("finished") {
                return AgentStatus {
                    state: AgentState::Completed,
                    confidence: ev.strength,
                    last_evidence: Some((*ev).clone()),
                };
            }
        }

        // B. Failure / Error marker
        for ev in &active_evidence {
            let desc = ev.description.to_lowercase();
            if desc.contains("error") || desc.contains("failed") {
                return AgentStatus {
                    state: AgentState::Failed,
                    confidence: ev.strength,
                    last_evidence: Some((*ev).clone()),
                };
            }
        }

        // C. Waiting for user input / permission marker
        for ev in &active_evidence {
            let desc = ev.description.to_lowercase();
            if desc.contains("waiting") || desc.contains("prompt_user") || desc.contains("confirmation") {
                return AgentStatus {
                    state: AgentState::Waiting,
                    confidence: ev.strength,
                    last_evidence: Some((*ev).clone()),
                };
            }
        }

        // D. Active tool execution / generation log evidence
        for ev in &active_evidence {
            let desc = ev.description.to_lowercase();
            if desc.contains("generation") || desc.contains("tool") || desc.contains("thinking") {
                return AgentStatus {
                    state: AgentState::Working,
                    confidence: ev.strength,
                    last_evidence: Some((*ev).clone()),
                };
            }
        }

        // E. Process only evidence (low confidence)
        for ev in &active_evidence {
            let desc = ev.description.to_lowercase();
            if desc.contains("process") {
                return AgentStatus {
                    state: AgentState::Working,
                    confidence: ev.strength, // ~0.35 - 0.40
                    last_evidence: Some((*ev).clone()),
                };
            }
        }

        AgentStatus {
            state: AgentState::Unknown,
            confidence: 0.1,
            last_evidence: last_ev,
        }
    }
}
