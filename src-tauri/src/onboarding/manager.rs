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
    /// Serializes complete/reset so concurrent IPC calls cannot interleave
    /// DB/file writes into a split-brain state.
    op_lock: std::sync::Mutex<()>,
}

impl OnboardingManager {
    pub fn new() -> Self {
        let storage_path = dirs::data_dir()
            .map(|p| p.join("Dex").join("onboarding.json"))
            .unwrap_or_else(|| PathBuf::from("onboarding.json"));

        // DB (authoritative) first; a corrupt DB value falls through to
        // the JSON file instead of silently defaulting to "not completed"
        // (which resurrects the wizard over a valid file state).
        let from_db = crate::storage::Database::shared()
            .and_then(|db| db.get_kv("onboarding_status"))
            .and_then(|json| {
                match serde_json::from_str::<OnboardingStatus>(&json) {
                    Ok(s) => Some(s),
                    Err(e) => {
                        log::warn!(target: "onboarding", "corrupt onboarding_status in DB ({e}); falling back to file");
                        None
                    }
                }
            });
        let initial_status = from_db
            .or_else(|| {
                if storage_path.exists() {
                    fs::read_to_string(&storage_path)
                        .ok()
                        .and_then(|json| serde_json::from_str::<OnboardingStatus>(&json).ok())
                } else {
                    None
                }
            })
            .unwrap_or_default();

        Self {
            status: RwLock::new(initial_status),
            storage_path,
            op_lock: std::sync::Mutex::new(()),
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

    /// Atomically write the JSON mirror (temp file in the same directory +
    /// rename): a crash mid-write must not truncate the only fallback copy.
    fn write_status_file(&self, status: &OnboardingStatus) -> Result<(), String> {
        use std::io::Write;
        if let Some(parent) = self.storage_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create the onboarding directory: {e}"))?;
        }
        let json = serde_json::to_string_pretty(status).map_err(|e| e.to_string())?;
        let tmp_path = self.storage_path.with_extension("json.tmp");
        {
            let mut f = fs::File::create(&tmp_path)
                .map_err(|e| format!("Failed to write the onboarding status file: {e}"))?;
            f.write_all(json.as_bytes())
                .and_then(|_| f.sync_all())
                .map_err(|e| format!("Failed to write the onboarding status file: {e}"))?;
        }
        fs::rename(&tmp_path, &self.storage_path)
            .map_err(|e| format!("Failed to write the onboarding status file: {e}"))?;
        Ok(())
    }

    pub fn complete_onboarding(&self, default_provider: String) -> Result<(), String> {
        let _op = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let default_provider = validate_provider_id(&default_provider)?;
        let now = Utc::now().to_rfc3339();
        let new_status = OnboardingStatus {
            is_completed: true,
            completed_at: Some(now),
            current_step: 6,
            default_provider,
        };
        let previous = self.get_status();

        // File first (atomic), then DB. If the DB write fails, restore the
        // previous file state so the two stores cannot split-brain into
        // "DB says incomplete, file says complete" (or vice versa). When
        // no DB is reachable at all this is logged as degraded instead of
        // silently skipped.
        self.write_status_file(&new_status)?;
        match crate::storage::Database::shared() {
            Some(db) => {
                let json = serde_json::to_string(&new_status).map_err(|e| e.to_string())?;
                if let Err(e) = db.set_kv("onboarding_status", &json) {
                    let _ = self.write_status_file(&previous);
                    return Err(format!("Failed to persist onboarding status: {e}"));
                }
            }
            None => {
                log::warn!(target: "onboarding", "onboarding status persisted to file only (database unavailable)");
            }
        }

        {
            let mut guard = self.status.write().unwrap_or_else(|e| e.into_inner());
            *guard = new_status;
        }
        Ok(())
    }

    pub fn reset_onboarding(&self) -> Result<(), String> {
        let _op = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let new_status = OnboardingStatus::default();
        let previous = self.get_status();

        if self.storage_path.exists() {
            fs::remove_file(&self.storage_path)
                .map_err(|e| format!("Failed to remove the onboarding status file: {e}"))?;
        }
        match crate::storage::Database::shared() {
            Some(db) => {
                if let Err(e) = db.delete_kv("onboarding_status") {
                    // Restore the file copy so the surviving DB row and
                    // the file stay consistent with the pre-reset state.
                    let _ = self.write_status_file(&previous);
                    return Err(format!("Failed to clear the onboarding status: {e}"));
                }
            }
            None => {
                log::warn!(target: "onboarding", "onboarding reset applied to file only (database unavailable)");
            }
        }

        {
            let mut guard = self.status.write().unwrap_or_else(|e| e.into_inner());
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
