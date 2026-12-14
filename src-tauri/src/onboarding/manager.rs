//! Onboarding Manager & First-Run Coordinator

use super::types::OnboardingStatus;
use chrono::Utc;
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

/// Provider ids accepted as the onboarding default. The value is stored
/// and later used as the active provider, so an unknown id is rejected
/// instead of being persisted and later resolved to a foreign endpoint.
const KNOWN_PROVIDERS: &[&str] = &[
    "grok",
    "xai",
    "groq",
    "gemini",
    "deepseek",
    "openai",
    "anthropic",
    "ollama",
    "openrouter",
    "nvidia",
    "custom",
    "local-vosk",
    "local-react",
    "local-offline",
];

/// Validate a provider id supplied by the onboarding wizard.
fn validate_provider_id(provider: &str) -> Result<String, String> {
    let trimmed = provider.trim();
    if trimmed.is_empty() {
        return Err("Onboarding default provider must not be empty".to_string());
    }
    if trimmed.len() > 64 {
        return Err("Onboarding default provider id is too long".to_string());
    }
    let lower = trimmed.to_lowercase();
    if !KNOWN_PROVIDERS.contains(&lower.as_str()) {
        return Err(format!("Unknown provider '{trimmed}' for onboarding"));
    }
    Ok(lower)
}

pub struct OnboardingManager {
    status: RwLock<OnboardingStatus>,
    storage_path: PathBuf,
}

impl OnboardingManager {
    pub fn new() -> Self {
        let storage_path = dirs::data_dir()
            .map(|p| p.join("Dex").join("onboarding.json"))
            .unwrap_or_else(|| PathBuf::from("onboarding.json"));

        let initial_status = if let Ok(db) = crate::storage::Database::open_default() {
            if let Some(json) = db.get_kv("onboarding_status") {
                serde_json::from_str::<OnboardingStatus>(&json).unwrap_or_default()
            } else if storage_path.exists() {
                fs::read_to_string(&storage_path)
                    .ok()
                    .and_then(|json| serde_json::from_str::<OnboardingStatus>(&json).ok())
                    .unwrap_or_default()
            } else {
                OnboardingStatus::default()
            }
        } else if storage_path.exists() {
            fs::read_to_string(&storage_path)
                .ok()
                .and_then(|json| serde_json::from_str::<OnboardingStatus>(&json).ok())
                .unwrap_or_default()
        } else {
            OnboardingStatus::default()
        };

        Self {
            status: RwLock::new(initial_status),
            storage_path,
        }
    }

    pub fn get_status(&self) -> OnboardingStatus {
        // A poisoned lock must not reset the onboarding state (that would
        // resurrect the wizard for an already-configured install).
        self.status
            .read()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn complete_onboarding(&self, default_provider: String) -> Result<(), String> {
        let default_provider = validate_provider_id(&default_provider)?;
        let now = Utc::now().to_rfc3339();
        let new_status = OnboardingStatus {
            is_completed: true,
            completed_at: Some(now),
            current_step: 6,
            default_provider,
        };

        // Persist before reporting success: a status that cannot be stored
        // must not be shown as "onboarding complete" when the next launch
        // brings the wizard back.
        if let Ok(db) = crate::storage::Database::open_default() {
            let json = serde_json::to_string(&new_status).map_err(|e| e.to_string())?;
            db.set_kv("onboarding_status", &json)
                .map_err(|e| format!("Failed to persist onboarding status: {e}"))?;
        }
        if let Some(parent) = self.storage_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create the onboarding directory: {e}"))?;
        }
        let json = serde_json::to_string_pretty(&new_status).map_err(|e| e.to_string())?;
        fs::write(&self.storage_path, json)
            .map_err(|e| format!("Failed to write the onboarding status file: {e}"))?;

        {
            let mut guard = self.status.write().map_err(|e| e.to_string())?;
            *guard = new_status;
        }
        Ok(())
    }

    pub fn reset_onboarding(&self) -> Result<(), String> {
        let new_status = OnboardingStatus::default();

        if let Ok(db) = crate::storage::Database::open_default() {
            db.delete_kv("onboarding_status")
                .map_err(|e| format!("Failed to clear the onboarding status: {e}"))?;
        }
        if self.storage_path.exists() {
            fs::remove_file(&self.storage_path)
                .map_err(|e| format!("Failed to remove the onboarding status file: {e}"))?;
        }

        {
            let mut guard = self.status.write().map_err(|e| e.to_string())?;
            *guard = new_status;
        }
        Ok(())
    }
}

impl Default for OnboardingManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_provider_id_is_validated() {
        assert_eq!(validate_provider_id("Groq").unwrap(), "groq");
        assert_eq!(validate_provider_id(" ollama ").unwrap(), "ollama");
        assert!(validate_provider_id("").is_err());
        assert!(validate_provider_id("   ").is_err());
        // An unknown id must never be persisted: it would later be
        // resolved to a foreign provider endpoint.
        assert!(validate_provider_id("evil-provider").is_err());
        assert!(validate_provider_id("gsk_secret").is_err());
        assert!(validate_provider_id(&"a".repeat(65)).is_err());
    }
}
