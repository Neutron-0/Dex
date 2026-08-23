//! External Agent Awareness Root
//!
//! Provides non-invasive observation of Cursor and Claude Code, incremental log tailing,
//! evidence-based state resolution, and milestone activity emission.

pub mod adapter;
pub mod claude;
pub mod cursor;
pub mod monitor;
pub mod resolver;
pub mod tailer;
pub mod types;

pub use adapter::{AgentAdapter, AgentError};
pub use claude::ClaudeCodeAdapter;
pub use cursor::CursorAdapter;
pub use monitor::AgentMonitor;
pub use resolver::AgentStateResolver;
pub use tailer::{LogTailer, LogTailOffset};
pub use types::{
    AdapterDataContract, AgentInstallation, AgentSession, AgentState, AgentStatus, AgentType,
    Evidence, EvidenceSource,
};
