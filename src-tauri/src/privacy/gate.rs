//! Privacy Gate — Enforcement Point for All Context & Signal Ingestion

use super::types::{ContextRequest, PrivacyPolicy, SignalType};
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

#[derive(Debug, PartialEq, Eq)]
pub enum PrivacyError {
    SignalNotPermitted(SignalType),
    LocalModeEgressBlocked,
    InvalidPurpose(String),
}

impl fmt::Display for PrivacyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SignalNotPermitted(sig) => write!(f, "Privacy policy denied access to signal: {sig:?}"),
            Self::LocalModeEgressBlocked => write!(f, "Cloud network egress blocked by local-only privacy mode"),
            Self::InvalidPurpose(msg) => write!(f, "Invalid purpose for context request: {msg}"),
        }
    }
}

impl std::error::Error for PrivacyError {}

pub struct PrivacyGate {
    policy: RwLock<PrivacyPolicy>,
    storage_path: PathBuf,
}

impl PrivacyGate {
    pub fn new() -> Self {
        let storage_path = dirs::data_dir()
            .map(|p| p.join("Dex").join("privacy.json"))
            .unwrap_or_else(|| PathBuf::from("privacy.json"));

        let initial_policy = if storage_path.exists() {
            fs::read_to_string(&storage_path)
                .ok()
                .and_then(|json| serde_json::from_str::<PrivacyPolicy>(&json).ok())
                .unwrap_or_default()
        } else {
            PrivacyPolicy::default()
        };

        Self {
            policy: RwLock::new(initial_policy),
            storage_path,
        }
    }

    pub fn with_policy(policy: PrivacyPolicy) -> Self {
        Self {
            policy: RwLock::new(policy),
            storage_path: PathBuf::from("privacy_test.json"),
        }
    }

    /// Check if a context/signal request is permitted under current privacy policy
    pub fn check_access(&self, req: &ContextRequest) -> Result<(), PrivacyError> {
        let policy = self.policy.read().map_err(|_| PrivacyError::InvalidPurpose("Lock poison".into()))?;

        // 1. Strict Local-Only Mode Egress Gate
        if policy.local_only_mode && req.signal == SignalType::CloudProviderEgress {
            return Err(PrivacyError::LocalModeEgressBlocked);
        }

        // 2. Signal-specific policy gates
        let permitted = match req.signal {
            SignalType::AudioCapture => policy.allow_audio_capture,
            SignalType::ScreenCapture => policy.allow_screen_capture,
            SignalType::WindowInspection => policy.allow_window_inspection,
            SignalType::AgentObservation => policy.allow_agent_observation,
            SignalType::CloudProviderEgress => policy.allow_cloud_egress,
            SignalType::Telemetry => policy.allow_telemetry,
        };

        if permitted {
            Ok(())
        } else {
            Err(PrivacyError::SignalNotPermitted(req.signal))
        }
    }

    pub fn get_policy(&self) -> PrivacyPolicy {
        self.policy.read().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn update_policy(&self, new_policy: PrivacyPolicy) -> Result<(), String> {
        {
            let mut guard = self.policy.write().map_err(|e| e.to_string())?;
            *guard = new_policy.clone();
        }

        // Non-fatal persistence
        if let Some(parent) = self.storage_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&new_policy) {
            let _ = fs::write(&self.storage_path, json);
        }

        Ok(())
    }
}

impl Default for PrivacyGate {
    fn default() -> Self {
        Self::new()
    }
}
