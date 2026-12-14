//! Normalized Activity Domain Types

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivitySeverity {
    Info,
    Success,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityStatus {
    Started,
    Progress,
    Completed,
    Failed,
    WaitingApproval,
    Cancelled,
    Idle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivitySource {
    DexExecution,
    DexVoice,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ActivityCorrelation {
    pub execution_id: Option<String>,
    pub step_id: Option<String>,
    pub tool_call_id: Option<String>,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityItem {
    pub id: String,
    pub timestamp_ms: u64,
    pub source: ActivitySource,
    pub title: String,
    pub summary: String,
    pub severity: ActivitySeverity,
    pub status: ActivityStatus,
    pub correlation: ActivityCorrelation,
    pub occurrences: u32,
}
