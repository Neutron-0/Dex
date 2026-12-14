//! External Agent Monitor Service
//!
//! Periodic evidence collection and state resolution orchestrator. Emits normalized
//! ActivityItems over the central ActivityBus upon meaningful external agent transitions.

use super::adapter::AgentAdapter;
use super::claude::ClaudeCodeAdapter;
use super::cursor::CursorAdapter;
use super::resolver::AgentStateResolver;
use super::types::{AgentInstallation, AgentSession, AgentState, AgentStatus, AgentType, Evidence};
use crate::activity::{
    ActivityBus, ActivityCorrelation, ActivityItem, ActivitySeverity, ActivitySource, ActivityStatus,
};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub struct AgentMonitor {
    adapters: Vec<Box<dyn AgentAdapter>>,
    sessions: RwLock<HashMap<AgentType, AgentSession>>,
    /// Retained evidence per agent (until expiry). Log markers are
    /// one-shot per poll: without retention the state flipped
    /// Completed -> Working on the very next poll (process-only evidence)
    /// and the session was silently replaced.
    evidence_cache: HashMap<AgentType, Vec<Evidence>>,
    activity_bus: Arc<ActivityBus>,
}

impl AgentMonitor {
    pub fn new(activity_bus: Arc<ActivityBus>) -> Self {
        let adapters: Vec<Box<dyn AgentAdapter>> = vec![
            Box::new(CursorAdapter::new()),
            Box::new(ClaudeCodeAdapter::new()),
        ];

        Self {
            adapters,
            sessions: RwLock::new(HashMap::new()),
            evidence_cache: HashMap::new(),
            activity_bus,
        }
    }

    /// Poll all registered adapters, resolve states, and emit activities on meaningful transitions
    pub fn poll_once(&mut self) {
        let now = Utc::now();
        let mut transitions_to_emit = Vec::new();

        // 1. Collect evidence, retain it until expiry, resolve per agent.
        let mut resolved_results: Vec<(AgentType, AgentStatus)> = Vec::new();
        for adapter in self.adapters.iter_mut() {
            let agent_type = adapter.agent_type();
            let fresh = match adapter.collect_evidence() {
                Ok(ev) => ev,
                Err(e) => {
                    log::warn!(target: "agents", "evidence collection failed for {agent_type:?}: {e}");
                    Vec::new()
                }
            };
            let cache = self.evidence_cache.entry(agent_type).or_default();
            cache.retain(|e| !e.is_stale(now));
            cache.extend(fresh);
            // Bound retained evidence per agent (newest kept).
            const MAX_RETAINED_EVIDENCE: usize = 50;
            if cache.len() > MAX_RETAINED_EVIDENCE {
                let excess = cache.len() - MAX_RETAINED_EVIDENCE;
                cache.drain(..excess);
            }
            let new_status = AgentStateResolver::resolve(cache);
            resolved_results.push((agent_type, new_status));
        }

        // 2. Update sessions every poll (status/activity stay fresh);
        // replace the session identity only when entering Working.
        {
            let mut sessions_guard =
                self.sessions.write().unwrap_or_else(|e| e.into_inner());
            for (agent_type, new_status) in resolved_results {
                let prev_status = sessions_guard
                    .get(&agent_type)
                    .map(|s| s.status.clone())
                    .unwrap_or_default();
                let state_changed = prev_status.state != new_status.state;
                let entering_working = state_changed
                    && new_status.state == AgentState::Working;

                match sessions_guard.get_mut(&agent_type) {
                    Some(session) if !entering_working => {
                        session.status = new_status.clone();
                        if new_status.last_evidence.is_some()
                            || new_status.state != AgentState::Idle
                        {
                            session.last_activity = now;
                        }
                    }
                    _ => {
                        sessions_guard.insert(
                            agent_type,
                            AgentSession {
                                id: format!("{agent_type:?}-{now:?}"),
                                agent_type,
                                workspace: None,
                                status: new_status.clone(),
                                task: None,
                                started_at: now,
                                last_activity: now,
                            },
                        );
                    }
                }
                if state_changed {
                    transitions_to_emit.push((agent_type, prev_status, new_status));
                }
            }
        }

        // 3. Emit transitions to ActivityBus
        for (agent_type, prev, next) in transitions_to_emit {
            self.emit_activity_for_transition(agent_type, &prev, &next);
        }
    }

    pub fn get_sessions(&self) -> Vec<AgentSession> {
        // Recover from a poisoned lock instead of reporting no sessions:
        // the sessions map itself is intact (poison only marks a past
        // panic mid-write).
        let guard = self.sessions.read().unwrap_or_else(|e| e.into_inner());
        guard.values().cloned().collect()
    }

    pub fn detect_installations(&self) -> Vec<AgentInstallation> {
        let mut out = Vec::new();
        for a in self.adapters.iter() {
            match a.detect_installation() {
                Ok(Some(inst)) => out.push(inst),
                Ok(None) => {}
                Err(e) => {
                    log::warn!(target: "agents", "installation detection failed: {e}");
                }
            }
        }
        out
    }

    fn emit_activity_for_transition(
        &self,
        agent_type: AgentType,
        prev: &AgentStatus,
        next: &AgentStatus,
    ) {
        let name = match agent_type {
            AgentType::Cursor => "Cursor",
            AgentType::ClaudeCode => "Claude Code",
        };

        // Emit on entering any meaningful state, whatever the previous
        // state was (the old Working-anchored pairs missed completions
        // when a poll jumped Idle -> Completed or Waiting -> Completed).
        let _ = prev;
        let item = match next.state {
            AgentState::Working => {
                Some(ActivityItem {
                    id: format!("ext_{agent_type:?}_work_{}", Utc::now().timestamp_millis()),
                    timestamp_ms: Utc::now().timestamp_millis() as u64,
                    source: ActivitySource::System,
                    title: format!("{name} Active"),
                    summary: format!("Dex observed {name} working (confidence {}%)", (next.confidence * 100.0) as u32),
                    severity: ActivitySeverity::Info,
                    status: ActivityStatus::Started,
                    correlation: ActivityCorrelation::default(),
                    occurrences: 1,
                })
            }
            AgentState::Waiting => {
                Some(ActivityItem {
                    id: format!("ext_{agent_type:?}_wait_{}", Utc::now().timestamp_millis()),
                    timestamp_ms: Utc::now().timestamp_millis() as u64,
                    source: ActivitySource::System,
                    title: format!("{name} Needs Input"),
                    summary: format!("{name} is waiting for user response (confidence {}%)", (next.confidence * 100.0) as u32),
                    severity: ActivitySeverity::Warning,
                    status: ActivityStatus::WaitingApproval,
                    correlation: ActivityCorrelation::default(),
                    occurrences: 1,
                })
            }
            AgentState::Completed => {
                Some(ActivityItem {
                    id: format!("ext_{agent_type:?}_done_{}", Utc::now().timestamp_millis()),
                    timestamp_ms: Utc::now().timestamp_millis() as u64,
                    source: ActivitySource::System,
                    title: format!("{name} Completed"),
                    summary: format!("{name} completed generation session (confidence {}%)", (next.confidence * 100.0) as u32),
                    severity: ActivitySeverity::Success,
                    status: ActivityStatus::Completed,
                    correlation: ActivityCorrelation::default(),
                    occurrences: 1,
                })
            }
            AgentState::Failed => {
                Some(ActivityItem {
                    id: format!("ext_{agent_type:?}_fail_{}", Utc::now().timestamp_millis()),
                    timestamp_ms: Utc::now().timestamp_millis() as u64,
                    source: ActivitySource::System,
                    title: format!("{name} Error"),
                    summary: format!("{name} encountered execution error",),
                    severity: ActivitySeverity::Error,
                    status: ActivityStatus::Failed,
                    correlation: ActivityCorrelation::default(),
                    occurrences: 1,
                })
            }
            AgentState::Idle => {
                // Working -> Idle is a real stop worth one activity line;
                // Unknown -> Idle at first sight is noise.
                if prev.state == AgentState::Working {
                    Some(ActivityItem {
                        id: format!("ext_{agent_type:?}_idle_{}", Utc::now().timestamp_millis()),
                        timestamp_ms: Utc::now().timestamp_millis() as u64,
                        source: ActivitySource::System,
                        title: format!("{name} Idle"),
                        summary: format!("{name} is no longer working"),
                        severity: ActivitySeverity::Info,
                        status: ActivityStatus::Idle,
                        correlation: ActivityCorrelation::default(),
                        occurrences: 1,
                    })
                } else {
                    None
                }
            }
            AgentState::Unknown => None,
        };

        if let Some(act) = item {
            self.activity_bus.publish(act);
        }
    }
}
