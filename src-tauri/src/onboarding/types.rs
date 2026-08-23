//! Onboarding and Environment Diagnostics Domain Types

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OnboardingStatus {
    pub is_completed: bool,
    pub completed_at: Option<String>,
    pub current_step: u32,
    pub default_provider: String,
}

impl Default for OnboardingStatus {
    fn default() -> Self {
        Self {
            is_completed: false,
            completed_at: None,
            current_step: 1,
            default_provider: "local-offline".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EnvironmentReport {
    pub audio_device_available: bool,
    pub audio_device_name: Option<String>,
    pub hotkeys_registered: bool,
    pub vosk_model_ready: bool,
    pub vosk_model_path: Option<String>,
    pub active_provider: String,
    pub provider_ready: bool,
    pub cursor_detected: bool,
    pub claude_detected: bool,
}
