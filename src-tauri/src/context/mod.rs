//! Context Engine Subsystem Root

pub mod collector;
pub mod engine;
pub mod types;

pub use collector::Win32ContextCollector;
pub use engine::ContextEngine;
pub use types::{AppInfo, ContextSnapshot, WorkspaceInfo};
