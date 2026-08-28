//! Onboarding Manager & First-Run Coordinator

use super::types::OnboardingStatus;
use chrono::Utc;
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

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
        self.status.read().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn complete_onboarding(&self, default_provider: String) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let new_status = OnboardingStatus {
            is_completed: true,
            completed_at: Some(now),
            current_step: 6,
            default_provider,
        };

        {
            let mut guard = self.status.write().map_err(|e| e.to_string())?;
            *guard = new_status.clone();
        }

        // SQLite persistence
        if let Ok(db) = crate::storage::Database::open_default() {
            if let Ok(json) = serde_json::to_string(&new_status) {
                let _ = db.set_kv("onboarding_status", &json);
            }
        }

        // JSON file mirror
        if let Some(parent) = self.storage_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&new_status) {
            let _ = fs::write(&self.storage_path, json);
        }

        Ok(())
    }

    pub fn reset_onboarding(&self) -> Result<(), String> {
        let new_status = OnboardingStatus::default();

        {
            let mut guard = self.status.write().map_err(|e| e.to_string())?;
            *guard = new_status.clone();
        }

        if let Ok(db) = crate::storage::Database::open_default() {
            let _ = db.delete_kv("onboarding_status");
        }

        if self.storage_path.exists() {
            let _ = fs::remove_file(&self.storage_path);
        }

        Ok(())
    }
}

impl Default for OnboardingManager {
    fn default() -> Self {
        Self::new()
    }
}
