//! Privacy Gate — Central Enforcement Point for Signals, Egress & Secret Redaction

use super::egress::{DataEgressPolicy, EgressError};
use super::redaction::SecretRedactor;
use super::types::{ContextRequest, PrivacyPolicy, SignalType};
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

static SHARED_PRIVACY_GATE: OnceLock<Arc<PrivacyGate>> = OnceLock::new();

#[derive(Debug, PartialEq, Eq)]
pub enum PrivacyError {
    SignalNotPermitted(SignalType),
    LocalModeEgressBlocked,
    InvalidPurpose(String),
    EgressViolation(String),
}

impl fmt::Display for PrivacyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SignalNotPermitted(sig) => write!(f, "Privacy policy denied access to signal: {sig:?}"),
            Self::LocalModeEgressBlocked => write!(f, "Cloud network egress blocked by local-only privacy mode"),
            Self::InvalidPurpose(msg) => write!(f, "Invalid purpose for context request: {msg}"),
            Self::EgressViolation(msg) => write!(f, "Egress violation: {msg}"),
        }
    }
}

impl std::error::Error for PrivacyError {}

impl From<EgressError> for PrivacyError {
    fn from(err: EgressError) -> Self {
        Self::EgressViolation(err.to_string())
    }
}

pub struct PrivacyGate {
    policy: RwLock<PrivacyPolicy>,
    storage_path: Option<PathBuf>,
}

impl PrivacyGate {
    /// Returns the process-wide shared `PrivacyGate` instance.
    pub fn shared() -> &'static Arc<Self> {
        SHARED_PRIVACY_GATE.get_or_init(|| Arc::new(Self::new()))
    }

    pub fn new() -> Self {
        let storage_path = dirs::data_dir()
            .map(|p| p.join("Dex").join("privacy.json"))
            .unwrap_or_else(|| PathBuf::from("privacy.json"));

        let initial_policy = if let Ok(db) = crate::storage::Database::open_default() {
            if let Some(json) = db.get_kv("privacy_policy") {
                serde_json::from_str::<PrivacyPolicy>(&json).unwrap_or_default()
            } else if storage_path.exists() {
                fs::read_to_string(&storage_path)
                    .ok()
                    .and_then(|json| serde_json::from_str::<PrivacyPolicy>(&json).ok())
                    .unwrap_or_default()
            } else {
                PrivacyPolicy::default()
            }
        } else if storage_path.exists() {
            fs::read_to_string(&storage_path)
                .ok()
                .and_then(|json| serde_json::from_str::<PrivacyPolicy>(&json).ok())
                .unwrap_or_default()
        } else {
            PrivacyPolicy::default()
        };

        Self {
            policy: RwLock::new(initial_policy),
            storage_path: Some(storage_path),
        }
    }

    /// Create an isolated in-memory `PrivacyGate` with a fixed policy (for tests).
    pub fn with_policy(policy: PrivacyPolicy) -> Self {
        Self {
            policy: RwLock::new(policy),
            storage_path: None,
        }
    }

    /// Authoritative backend enforcement for all context and signal requests
    pub fn check_access(&self, req: &ContextRequest) -> Result<(), PrivacyError> {
        let policy = self.policy.read().map_err(|_| PrivacyError::InvalidPurpose("Lock poisoned".into()))?;

        // 1. Strict Local-Only Mode Egress Gate
        if policy.local_only_mode && req.signal == SignalType::CloudProviderEgress {
            return Err(PrivacyError::LocalModeEgressBlocked);
        }

        // 2. Granular Signal Gates
        let permitted = match req.signal {
            SignalType::AudioCapture => policy.allow_audio_capture,
            SignalType::ScreenCapture => policy.allow_screen_capture,
            SignalType::ForegroundApp => policy.allow_window_inspection,
            SignalType::WindowTitle => policy.allow_window_inspection,
            SignalType::SelectedText => policy.allow_selected_text,
            SignalType::ClipboardRead => policy.allow_clipboard_read,
            SignalType::WorkspaceInspection => policy.allow_workspace_inspection,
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

    /// Authoritative validation of outbound network payload at the last network boundary
    pub fn validate_egress(&self, payload: &str, destination: &str) -> Result<String, PrivacyError> {
        let policy = self.policy.read().map_err(|_| PrivacyError::InvalidPurpose("Lock poisoned".into()))?;
        DataEgressPolicy::validate_outbound(payload, destination, &policy).map_err(|e| e.into())
    }

    /// Redact detected secrets before persisting or displaying logs / execution data
    pub fn sanitize_text(&self, input: &str) -> String {
        SecretRedactor::redact(input)
    }

    pub fn get_policy(&self) -> PrivacyPolicy {
        self.policy.read().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn update_policy(&self, new_policy: PrivacyPolicy) -> Result<(), String> {
        // Persist before applying: the SQLite row is authoritative, so a
        // swallowed write would revert the policy on the next launch while
        // the UI shows the new one.
        if let Some(ref storage_path) = self.storage_path {
            // SQLite persistence
            if let Ok(db) = crate::storage::Database::open_default() {
                let json = serde_json::to_string(&new_policy).map_err(|e| e.to_string())?;
                db.set_kv("privacy_policy", &json)
                    .map_err(|e| format!("Failed to persist the privacy policy: {e}"))?;
            }

            // JSON file mirror
            if let Some(parent) = storage_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create the privacy policy directory: {e}"))?;
            }
            let json = serde_json::to_string_pretty(&new_policy).map_err(|e| e.to_string())?;
            fs::write(storage_path, json)
                .map_err(|e| format!("Failed to write the privacy policy file: {e}"))?;
        }

        {
            let mut guard = self.policy.write().map_err(|e| e.to_string())?;
            *guard = new_policy;
        }

        Ok(())
    }
}

impl Default for PrivacyGate {
    fn default() -> Self {
        Self::new()
    }
}
