//! Privacy Domain Types & Signal Permission Model

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalType {
    AudioCapture,
    ScreenCapture,
    WindowInspection,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrivacyPolicy {
    pub allow_audio_capture: bool,
    pub allow_screen_capture: bool,
    pub allow_window_inspection: bool,
    pub allow_agent_observation: bool,
    pub allow_cloud_egress: bool,
    pub allow_telemetry: bool,
    pub local_only_mode: bool,
    pub retention_days: u32,
}

impl Default for PrivacyPolicy {
    fn default() -> Self {
        Self {
            allow_audio_capture: true,      // Required for local offline voice
            allow_screen_capture: false,    // Off by default until explicitly enabled
            allow_window_inspection: true,  // Safe title query
            allow_agent_observation: true,  // Local process/log tailing
            allow_cloud_egress: false,      // Strict local-first default
            allow_telemetry: false,         // No telemetry by default
            local_only_mode: true,
            retention_days: 7,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextRequest {
    pub signal: SignalType,
    pub purpose: PurposeTag,
    pub metadata: HashMap<String, String>,
}

impl ContextRequest {
    pub fn new(signal: SignalType, purpose: PurposeTag) -> Self {
        Self {
            signal,
            purpose,
            metadata: HashMap::new(),
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}
