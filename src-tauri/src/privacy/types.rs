//! Privacy Domain Types, Signal Permission Model & Data Sensitivity Classifications

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalType {
    AudioCapture,
    ScreenCapture,
    ForegroundApp,
    WindowTitle,
    SelectedText,
    ClipboardRead,
    WorkspaceInspection,
    AgentObservation,
    CloudProviderEgress,
    Telemetry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PurposeTag {
    Dictation,
    DirectTool,
    AgentObservation,
    Planning,
    Diagnostics,
    UserPrompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DataSensitivity {
    #[default]
    Public = 0,
    Internal = 1,
    Confidential = 2,
    Restricted = 3,
    Secret = 4,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrivacyPolicy {
    pub allow_audio_capture: bool,
    pub allow_screen_capture: bool,
    pub allow_window_inspection: bool,
    pub allow_clipboard_read: bool,
    pub allow_selected_text: bool,
    pub allow_workspace_inspection: bool,
    pub allow_agent_observation: bool,
    pub allow_cloud_egress: bool,
    pub allow_telemetry: bool,
    pub local_only_mode: bool,
    /// Opt-in consent for the local HTTP bridge to inject input
    /// (keystrokes/hotkeys/clicks/app launches) on behalf of API clients.
    /// Default off: a token alone must not confer keystroke injection.
    #[serde(default)]
    pub allow_bridge_actuation: bool,
    pub max_egress_sensitivity: DataSensitivity,
    pub retention_days: u32,
}

impl Default for PrivacyPolicy {
    fn default() -> Self {
        Self {
            allow_audio_capture: true,          // Required for local offline Vosk ASR
            allow_screen_capture: false,        // Off by default
            allow_window_inspection: true,      // Safe title / app queries
            allow_clipboard_read: false,        // Off by default
            allow_selected_text: true,          // For smart dictation insertion
            allow_workspace_inspection: true,   // For directory context
            allow_agent_observation: true,      // For Cursor / Claude Code
            allow_cloud_egress: false,          // Strict local-first default
            allow_telemetry: false,             // No telemetry by default
            local_only_mode: true,              // Enforce complete offline autonomy
            allow_bridge_actuation: false,      // Bridge input injection is opt-in
            max_egress_sensitivity: DataSensitivity::Internal,
            retention_days: 7,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextRequest {
    pub signal: SignalType,
    pub purpose: PurposeTag,
    pub requested_fields: Vec<String>,
    pub metadata: HashMap<String, String>,
}

impl ContextRequest {
    pub fn new(signal: SignalType, purpose: PurposeTag) -> Self {
        Self {
            signal,
            purpose,
            requested_fields: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.requested_fields.push(field.into());
        self
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}
