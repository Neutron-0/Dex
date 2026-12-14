//! Context Domain Types, App Info, Workspace & TTL-Bounded Context Snapshot

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppInfo {
    pub process_name: String,
    pub executable_path: Option<String>,
    pub process_id: u32,
    pub window_class: Option<String>,
    pub window_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceInfo {
    pub root_path: String,
    pub project_name: String,
    pub git_branch: Option<String>,
    pub is_git_repo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContextSnapshot {
    pub id: String,
    pub foreground_app: Option<AppInfo>,
    pub window_title: Option<String>,
    pub workspace: Option<WorkspaceInfo>,
    pub selected_text: Option<String>,
    pub screen_thumbnail_base64: Option<String>,
    pub captured_at_utc: String,
    pub ttl_seconds: u32,
}

impl ContextSnapshot {
    pub fn empty() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            foreground_app: None,
            window_title: None,
            workspace: None,
            selected_text: None,
            screen_thumbnail_base64: None,
            captured_at_utc: Utc::now().to_rfc3339(),
            ttl_seconds: 5,
        }
    }

    /// Check if this context snapshot has expired based on its TTL.
    /// A future timestamp (clock moved backward) is stale, not fresh:
    /// negative elapsed previously satisfied `< ttl` forever.
    pub fn is_fresh(&self) -> bool {
        if let Ok(captured) = DateTime::parse_from_rfc3339(&self.captured_at_utc) {
            let elapsed = Utc::now().signed_duration_since(captured.with_timezone(&Utc));
            elapsed.num_seconds() >= 0 && elapsed.num_seconds() < self.ttl_seconds as i64
        } else {
            false
        }
    }
}
