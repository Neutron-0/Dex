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
#[serde(rename_all = "snake_case", tag = "status", content = "detail")]
pub enum ProviderHealth {
    Ready,
    Degraded(String),
    Unavailable(String),
    NotConfigured,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProviderDescriptor {
    pub id: String,
    pub name: String,
    pub health: ProviderHealth,
    pub is_local: bool,
    pub models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EffectiveCapabilities {
    pub dictation_available: bool,
    pub voice_assistant_available: bool,
    pub local_planning_available: bool,
    pub cloud_planning_available: bool,
    pub agent_monitoring_available: bool,
    pub screen_tools_available: bool,
    pub offline_guaranteed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EnvironmentReport {
    pub audio_device_available: bool,
    pub audio_device_name: Option<String>,
    pub hotkeys_registered: bool,
    pub vosk_model_ready: bool,
    pub vosk_model_path: Option<String>,
    pub providers: Vec<ProviderDescriptor>,
    pub effective_capabilities: EffectiveCapabilities,
    pub cursor_detected: bool,
    pub claude_detected: bool,
}

/// Severity of one first-run / support preflight check.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PreflightStatus {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightCheck {
    pub id: String,
    pub label: String,
    pub status: PreflightStatus,
    pub detail: String,
    pub advice: Option<String>,
}

/// Hardware/OS readiness report shown at the end of onboarding and in
/// Settings → System Health. `status` is the worst individual status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightReport {
    pub status: PreflightStatus,
    pub checks: Vec<PreflightCheck>,
    pub generated_at: String,
}
