//! External Agent Adapter Trait & Data Contract

use super::types::{AdapterDataContract, AgentInstallation, AgentType, Evidence};
use std::fmt;

#[derive(Debug)]
pub enum AgentError {
    ProcessError(String),
    IoError(std::io::Error),
    ContractViolation(String),
    Unavailable,
}

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProcessError(s) => write!(f, "Process inspection failed: {s}"),
            Self::IoError(e) => write!(f, "Log reading failed: {e}"),
            Self::ContractViolation(s) => write!(f, "Contract violation: {s}"),
            Self::Unavailable => write!(f, "Agent unavailable"),
        }
    }
}

impl std::error::Error for AgentError {}

impl From<std::io::Error> for AgentError {
    fn from(err: std::io::Error) -> Self {
        Self::IoError(err)
    }
}

pub trait AgentAdapter: Send + Sync {
    /// Return the agent type (e.g. Cursor, ClaudeCode)
    fn agent_type(&self) -> AgentType;

    /// Return the explicit data contract declared by this adapter
    fn data_contract(&self) -> AdapterDataContract;

    /// Check if the agent is installed on the local system
    fn detect_installation(&self) -> Result<Option<AgentInstallation>, AgentError>;

    /// Collect current evidence (processes, incremental log markers).
    /// Must obey the declared data contract and not retain prohibited data.
    fn collect_evidence(&mut self) -> Result<Vec<Evidence>, AgentError>;
}
