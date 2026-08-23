//! External Agent Monitor Service
//!
//! Periodic evidence collection and state resolution orchestrator. Emits normalized
//! ActivityItems over the central ActivityBus upon meaningful external agent transitions.

use super::adapter::AgentAdapter;
use super::claude::ClaudeCodeAdapter;
use super::cursor::CursorAdapter;
use super::resolver::AgentStateResolver;
use super::types::{AgentInstallation, AgentSession, AgentState, AgentStatus, AgentType};
use crate::activity::{
    ActivityBus, ActivityCorrelation, ActivityItem, ActivitySeverity, ActivitySource, ActivityStatus,
};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub struct AgentMonitor {
    adapters: Vec<Box<dyn AgentAdapter>>,
    sessions: RwLock<HashMap<AgentType, AgentSession>>,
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
            activity_bus,
        }
    }

    /// Poll all registered adapters, resolve states, and emit activities on meaningful transitions
    pub fn poll_once(&mut self) {
        let now = Utc::now();
        let mut transitions_to_emit = Vec::new();

        // 1. Collect evidence and resolve status for each adapter
        let resolved_results: Vec<(AgentType, AgentStatus)> = self
            .adapters
            .iter_mut()
            .map(|adapter| {
                let agent_type = adapter.agent_type();
                let evidence = adapter.collect_evidence().unwrap_or_default();
                let new_status = AgentStateResolver::resolve(&evidence);
                (agent_type, new_status)
            })
            .collect();

        // 2. Update sessions and check for transitions
        if let Ok(mut sessions_guard) = self.sessions.write() {
            for (agent_type, new_status) in resolved_results {
                let prev_status = sessions_guard
                    .get(&agent_type)
                    .map(|s| s.status.clone())
                    .unwrap_or_default();

                if prev_status.state != new_status.state {
                    let session = AgentSession {
                        id: format!("{agent_type:?}-{now:?}"),
                        agent_type,
                        workspace: None,
                        status: new_status.clone(),
                        task: None,
                        started_at: now,
                        last_activity: now,
                    };
                    sessions_guard.insert(agent_type, session);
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
        let guard = match self.sessions.read() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        guard.values().cloned().collect()
    }

    pub fn detect_installations(&self) -> Vec<AgentInstallation> {
        self.adapters
            .iter()
            .filter_map(|a| a.detect_installation().ok().flatten())
            .collect()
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

        let item = match (prev.state, next.state) {
            (AgentState::Idle | AgentState::Unknown, AgentState::Working) => {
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
            (AgentState::Working, AgentState::Waiting) => {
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
            (AgentState::Working, AgentState::Completed) => {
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
            (AgentState::Working, AgentState::Failed) => {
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
            _ => None, // Suppress noise transitions
        };

        if let Some(act) = item {
            self.activity_bus.publish(act);
        }
    }
}
