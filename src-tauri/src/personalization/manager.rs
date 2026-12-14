//! Personalization Manager — Persistence & App-Specific Casing Resolution
//!
//! Controls declarative styling, user preferences, and app-to-casing mappings.
//! Authority Boundary: Owns presentation & styling rules ONLY — never security or execution.

use super::types::{AppStyleMapping, PersonalizationProfile};
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

/// Bound learned app mappings so a rogue/huge IPC payload cannot grow the
/// persisted profile without limit.
const MAX_APP_MAPPINGS: usize = 200;
const MAX_PROCESS_NAME_CHARS: usize = 128;
const MAX_TONE_CHARS: usize = 64;

/// Map any case-mode spelling to the small vocabulary the formatter knows.
/// Unknown values become "normal" instead of reaching `from_str_lenient` as
/// dead strings that silently disable developer casing.
fn normalize_case_mode(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "camel_case" | "camelcase" => "camel_case",
        "snake_case" | "snakecase" => "snake_case",
        "kebab_case" | "kebabcase" => "kebab_case",
        "pascal_case" | "pascalcase" => "pascal_case",
        "auto" => "auto",
        _ => "normal",
    }
    .to_string()
}

/// Reject mappings that would silently change behaviour for every app.
/// An empty `process_name` matches every process name via `contains("")`,
/// and a hand-edited JSON file can contain one.
fn sanitize_profile(profile: &mut PersonalizationProfile) {
    let mut seen: Vec<String> = Vec::new();
    profile.app_mappings.retain(|m| {
        let name = m.process_name.trim();
        if name.is_empty() || name.chars().count() > MAX_PROCESS_NAME_CHARS {
            return false;
        }
        let key = name.to_lowercase();
        if seen.iter().any(|s| s == &key) {
            return false;
        }
        seen.push(key);
        true
    });
    for mapping in profile.app_mappings.iter_mut() {
        mapping.process_name = mapping.process_name.trim().to_string();
        mapping.dev_case_mode = normalize_case_mode(&mapping.dev_case_mode);
    }
    profile.app_mappings.truncate(MAX_APP_MAPPINGS);
    profile.default_casing = normalize_case_mode(&profile.default_casing);
    let tone = profile.preferred_voice_tone.trim();
    profile.preferred_voice_tone = if tone.is_empty() {
        "calm".to_string()
    } else {
        tone.chars().take(MAX_TONE_CHARS).collect()
    };
}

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

    /// Persist `profile` to SQLite + JSON mirror (no locking here; callers
    /// hold the profile write lock so mutate→persist→apply is atomic
    /// against concurrent updates).
    fn persist_profile(&self, new_profile: &PersonalizationProfile) -> Result<(), String> {
        if let Some(ref storage_path) = self.storage_path {
            // SQLite persistence
            if let Some(db) = crate::storage::Database::shared() {
                let json = serde_json::to_string(&new_profile).map_err(|e| e.to_string())?;
                db.set_kv("personalization_profile", &json)
                    .map_err(|e| format!("Failed to persist the personalization profile: {e}"))?;
            }

            // JSON file mirror
            if let Some(parent) = storage_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create the personalization directory: {e}"))?;
            }
            let json = serde_json::to_string_pretty(new_profile).map_err(|e| e.to_string())?;
            fs::write(storage_path, json)
                .map_err(|e| format!("Failed to write the personalization profile: {e}"))?;
        }
        Ok(())
    }

    pub fn update_profile(&self, mut new_profile: PersonalizationProfile) -> Result<(), String> {
        // Normalize before persisting: the IPC payload and the on-disk JSON
        // are both untrusted input for this store.
        sanitize_profile(&mut new_profile);
        new_profile.updated_at_utc = chrono::Utc::now().to_rfc3339();

        // Hold the write lock across persist+apply so concurrent updates
        // cannot interleave into a lost-update (persist first: a profile
        // that cannot be stored must not be reported as saved).
        let mut guard = self.profile.write().map_err(|e| e.to_string())?;
        self.persist_profile(&new_profile)?;
        *guard = new_profile;
        Ok(())
    }

    pub fn set_mapping(&self, process_name: String, dev_case_mode: String) -> Result<(), String> {
        let process_name = process_name.trim().to_string();
        if process_name.is_empty() {
            return Err("Process name must not be empty".to_string());
        }
        if process_name.chars().count() > MAX_PROCESS_NAME_CHARS {
            return Err(format!(
                "Process name too long (max {MAX_PROCESS_NAME_CHARS} chars)"
            ));
        }
        let dev_case_mode = normalize_case_mode(&dev_case_mode);
        let lower = process_name.to_lowercase();

        // Mutate under the write lock (clone → mutate → persist → assign):
        // the old clone-outside/update_profile cycle lost concurrent
        // mapping writes.
        let mut guard = self.profile.write().map_err(|e| e.to_string())?;
        let mut profile = guard.clone();

        if let Some(existing) = profile
            .app_mappings
            .iter_mut()
            .find(|m| m.process_name.to_lowercase() == lower)
        {
            existing.dev_case_mode = dev_case_mode.clone();
        } else {
            if profile.app_mappings.len() >= MAX_APP_MAPPINGS {
                return Err(format!(
                    "Too many app mappings ({MAX_APP_MAPPINGS} max); remove one first"
                ));
            }
            profile.app_mappings.push(AppStyleMapping {
                process_name,
                dev_case_mode,
            });
        }

        sanitize_profile(&mut profile);
        profile.updated_at_utc = chrono::Utc::now().to_rfc3339();
        self.persist_profile(&profile)?;
        *guard = profile;
        Ok(())
    }

    /// Resolve the target dev casing mode for a given application process name
    pub fn resolve_casing_for_app(&self, app_process_name: &str) -> String {
        let profile = self.get_profile();
        let target = app_process_name.to_lowercase();

        for mapping in &profile.app_mappings {
            // Defensive: a legacy/hand-edited empty name matches every app.
            if mapping.process_name.trim().is_empty() {
                continue;
            }
            if target.contains(&mapping.process_name.to_lowercase()) {
                return normalize_case_mode(&mapping.dev_case_mode);
            }
        }

        normalize_case_mode(&profile.default_casing)
    }
}

impl Default for PersonalizationManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_or_duplicate_mappings_never_capture_every_app() {
        let mut profile = PersonalizationProfile::default();
        // Legacy/hand-edited entries: empty name, whitespace name, duplicate.
        profile.app_mappings.push(AppStyleMapping {
            process_name: String::new(),
            dev_case_mode: "pascal_case".to_string(),
        });
        profile.app_mappings.push(AppStyleMapping {
            process_name: "   ".to_string(),
            dev_case_mode: "camel_case".to_string(),
        });
        profile.app_mappings.push(AppStyleMapping {
            process_name: "code.exe".to_string(),
            dev_case_mode: "snake_case".to_string(),
        });
        let mgr = PersonalizationManager::with_profile(profile);

        // No app name matches the empty mappings; existing defaults win.
        assert_eq!(mgr.resolve_casing_for_app("notepad.exe"), "normal");
        assert_eq!(mgr.resolve_casing_for_app("code.exe"), "camel_case");
    }

    #[test]
    fn update_profile_normalizes_and_drops_invalid_mappings() {
        let mgr = PersonalizationManager::with_profile(PersonalizationProfile::default());
        let mut next = PersonalizationProfile {
            app_mappings: vec![
                AppStyleMapping {
                    process_name: "  ".to_string(),
                    dev_case_mode: "SnakeCase".to_string(),
                },
                AppStyleMapping {
                    process_name: " Zed.exe ".to_string(),
                    dev_case_mode: "PascalCase".to_string(),
                },
                AppStyleMapping {
                    process_name: "zed.exe".to_string(),
                    dev_case_mode: "normal".to_string(),
                },
            ],
            default_casing: "bogus".to_string(),
            auto_minimize_hud_after_dictation: true,
            preferred_voice_tone: "   ".to_string(),
            updated_at_utc: String::new(),
        };
        next.app_mappings.push(AppStyleMapping {
            process_name: "x".repeat(MAX_PROCESS_NAME_CHARS + 1),
            dev_case_mode: "normal".to_string(),
        });
        mgr.update_profile(next).unwrap();

        let stored = mgr.get_profile();
        assert_eq!(stored.app_mappings.len(), 1, "empty/duplicate/oversized mappings are dropped");
        assert_eq!(stored.app_mappings[0].process_name, "Zed.exe");
        assert_eq!(stored.app_mappings[0].dev_case_mode, "pascal_case");
        assert_eq!(stored.default_casing, "normal");
        assert_eq!(stored.preferred_voice_tone, "calm");
    }

    #[test]
    fn set_mapping_rejects_empty_names_and_caps_growth() {
        let mgr = PersonalizationManager::with_profile(PersonalizationProfile::default());
        assert!(mgr.set_mapping(String::new(), "normal".to_string()).is_err());
        assert!(mgr.set_mapping("   ".to_string(), "normal".to_string()).is_err());
        assert!(mgr
            .set_mapping("n".repeat(MAX_PROCESS_NAME_CHARS + 1), "normal".to_string())
            .is_err());

        // Case-mode spellings are normalized, not stored verbatim.
        mgr.set_mapping("slack.exe".to_string(), " SnakeCase ".to_string()).unwrap();
        assert_eq!(mgr.resolve_casing_for_app("slack.exe"), "snake_case");

        // Existing mapping is updated, not duplicated.
        mgr.set_mapping("slack.exe".to_string(), "kebab_case".to_string()).unwrap();
        let count = mgr
            .get_profile()
            .app_mappings
            .iter()
            .filter(|m| m.process_name.eq_ignore_ascii_case("slack.exe"))
            .count();
        assert_eq!(count, 1);
    }
}
