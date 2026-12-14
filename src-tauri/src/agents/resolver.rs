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

        // 2. Recency-first resolution: walk evidence newest-first (later
        // batch index wins ties — adapters emit in log order) and let the
        // newest categorized marker decide. The old whole-batch precedence
        // (any "completed" anywhere beat a newer error/working marker)
        // reported stale completions as current forever.
        let mut ordered: Vec<(usize, &Evidence)> =
            active_evidence.iter().copied().enumerate().collect();
        ordered.sort_by_key(|(idx, e)| (e.observed_at, *idx));
        ordered.reverse();

        let categorized = |desc: &str| -> Option<AgentState> {
            if desc.contains("completed") || desc.contains("done") || desc.contains("finished") {
                Some(AgentState::Completed)
            } else if desc.contains("error") || desc.contains("failed") {
                Some(AgentState::Failed)
            } else if desc.contains("waiting")
                || desc.contains("prompt_user")
                || desc.contains("confirmation")
            {
                Some(AgentState::Waiting)
            } else if desc.contains("generation")
                || desc.contains("tool")
                || desc.contains("thinking")
            {
                Some(AgentState::Working)
            } else {
                None
            }
        };

        for (_, ev) in &ordered {
            let desc = ev.description.to_lowercase();
            if let Some(state) = categorized(&desc) {
                return AgentStatus {
                    state,
                    confidence: ev.strength,
                    last_evidence: Some((*ev).clone()),
                };
            }
        }

        // 3. Process-only evidence means "installed and open", not
        // "working": an idle editor used to report Working indefinitely.
        for (_, ev) in &ordered {
            let desc = ev.description.to_lowercase();
            if desc.contains("process") {
                return AgentStatus {
                    state: AgentState::Idle,
                    confidence: ev.strength,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::types::EvidenceSource;
    use chrono::Duration;

    fn ev(desc: &str, age_secs: i64) -> Evidence {
        Evidence {
            source: EvidenceSource::LogFile,
            observed_at: Utc::now() - Duration::seconds(age_secs),
            description: desc.to_string(),
            strength: 0.8,
            expires_at: Some(Utc::now() + Duration::seconds(60)),
        }
    }

    #[test]
    fn newest_marker_wins_over_older_completion() {
        // Older "completed", newer "error": recency decides Failed.
        let status = AgentStateResolver::resolve(&[
            ev("task completed", 30),
            ev("execution error", 5),
        ]);
        assert_eq!(status.state, AgentState::Failed);

        // Older error, newer completion: Completed.
        let status = AgentStateResolver::resolve(&[
            ev("execution error", 30),
            ev("task completed", 5),
        ]);
        assert_eq!(status.state, AgentState::Completed);
    }

    #[test]
    fn process_only_evidence_is_idle_not_working() {
        let status = AgentStateResolver::resolve(&[ev("Cursor process actively running", 0)]);
        assert_eq!(status.state, AgentState::Idle);
    }
}
