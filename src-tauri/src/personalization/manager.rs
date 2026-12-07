//! Personalization Manager — Persistence & App-Specific Casing Resolution
//!
//! Controls declarative styling, user preferences, and app-to-casing mappings.
//! Authority Boundary: Owns presentation & styling rules ONLY — never security or execution.

use super::types::{AppStyleMapping, PersonalizationProfile};
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

pub struct PersonalizationManager {
    profile: RwLock<PersonalizationProfile>,
    storage_path: Option<PathBuf>,
}

impl PersonalizationManager {
    pub fn new() -> Self {
        let storage_path = dirs::data_dir()
            .map(|p| p.join("Dex").join("personalization.json"))
            .unwrap_or_else(|| PathBuf::from("personalization.json"));

        let initial_profile = if let Ok(db) = crate::storage::Database::open_default() {
            if let Some(json) = db.get_kv("personalization_profile") {
                serde_json::from_str::<PersonalizationProfile>(&json).unwrap_or_default()
            } else if storage_path.exists() {
                fs::read_to_string(&storage_path)
                    .ok()
                    .and_then(|json| serde_json::from_str::<PersonalizationProfile>(&json).ok())
                    .unwrap_or_default()
            } else {
                PersonalizationProfile::default()
            }
        } else if storage_path.exists() {
            fs::read_to_string(&storage_path)
                .ok()
                .and_then(|json| serde_json::from_str::<PersonalizationProfile>(&json).ok())
                .unwrap_or_default()
        } else {
            PersonalizationProfile::default()
        };

        Self {
            profile: RwLock::new(initial_profile),
            storage_path: Some(storage_path),
        }
    }

    /// Create an isolated in-memory `PersonalizationManager` (for tests).
    pub fn with_profile(profile: PersonalizationProfile) -> Self {
        Self {
            profile: RwLock::new(profile),
            storage_path: None,
        }
    }

    pub fn get_profile(&self) -> PersonalizationProfile {
        self.profile.read().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn update_profile(&self, mut new_profile: PersonalizationProfile) -> Result<(), String> {
        new_profile.updated_at_utc = chrono::Utc::now().to_rfc3339();

        {
            let mut guard = self.profile.write().map_err(|e| e.to_string())?;
            *guard = new_profile.clone();
        }

        if let Some(ref storage_path) = self.storage_path {
            // SQLite persistence
            if let Some(db) = crate::storage::Database::shared() {
                if let Ok(json) = serde_json::to_string(&new_profile) {
                    let _ = db.set_kv("personalization_profile", &json);
                }
            }

            // JSON file mirror
            if let Some(parent) = storage_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&new_profile) {
                let _ = fs::write(storage_path, json);
            }
        }

        Ok(())
    }

    pub fn set_mapping(&self, process_name: String, dev_case_mode: String) -> Result<(), String> {
        let mut profile = self.get_profile();
        let lower = process_name.to_lowercase();

        if let Some(existing) = profile.app_mappings.iter_mut().find(|m| m.process_name.to_lowercase() == lower) {
            existing.dev_case_mode = dev_case_mode;
        } else {
            profile.app_mappings.push(AppStyleMapping {
                process_name,
                dev_case_mode,
            });
        }

        self.update_profile(profile)
    }

    /// Resolve the target dev casing mode for a given application process name
    pub fn resolve_casing_for_app(&self, app_process_name: &str) -> String {
        let profile = self.get_profile();
        let target = app_process_name.to_lowercase();

        for mapping in &profile.app_mappings {
            if target.contains(&mapping.process_name.to_lowercase()) {
                return mapping.dev_case_mode.clone();
            }
        }

        profile.default_casing
    }
}

impl Default for PersonalizationManager {
    fn default() -> Self {
        Self::new()
    }
}
