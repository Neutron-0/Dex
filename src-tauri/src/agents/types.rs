//! External Agent Awareness Domain Types

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentType {
    Cursor,
    ClaudeCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    #[default]
    Unknown,
    Idle,
    Working,
    Waiting,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceSource {
    Process,
    LogFile,
    FileSystem,
    Hook,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Evidence {
    pub source: EvidenceSource,
    pub observed_at: DateTime<Utc>,
    pub description: String,
    pub strength: f32, // 0.0 to 1.0
    pub expires_at: Option<DateTime<Utc>>,
}

impl Evidence {
    pub fn is_stale(&self, now: DateTime<Utc>) -> bool {
        if let Some(exp) = self.expires_at {
            now > exp
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentStatus {
    pub state: AgentState,
    pub confidence: f32, // 0.0 to 1.0
    pub last_evidence: Option<Evidence>,
}

impl Default for AgentStatus {
    fn default() -> Self {
        Self {
            state: AgentState::Unknown,
            confidence: 0.0,
            last_evidence: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentSession {
    pub id: String,
    pub agent_type: AgentType,
    pub workspace: Option<String>,
    pub status: AgentStatus,
    pub task: Option<String>,
    pub started_at: DateTime<Utc>,
    pub last_activity: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct AdapterDataContract {
    pub allowed_process_sources: Vec<String>,
    pub allowed_log_locations: Vec<PathBuf>,
    pub polling_interval: Duration,
    pub retained_metadata: Vec<String>,
    pub prohibited_data: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInstallation {
    pub agent_type: AgentType,
    pub is_installed: bool,
    pub executable_path: Option<String>,
    pub log_path: Option<String>,
    pub version: Option<String>,
}
