//! Language Profile Configuration for Smart Dictation
//!
//! Controls casing, punctuation interpretation, filler word removal, and developer formatting styles.
//! Persisted to `config_dir/Dex/language_profile.json` (same store as the
//! personal dictionary) so UI changes survive a restart instead of silently
//! reverting to defaults.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Bound on the persisted language code (`en`, `en-us`, `pt-BR`, …).
pub const MAX_LANGUAGE_CHARS: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageProfile {
    /// Enable natural punctuation replacement (e.g. "comma" -> ",")
    pub spoken_punctuation: bool,
    /// Enable automatic filler word removal (e.g. "um", "uh")
    pub remove_fillers: bool,
    /// Auto-capitalize first letter of sentences
    pub auto_capitalize: bool,
    /// Developer mode identifier formatting (None, CamelCase, SnakeCase, Auto)
    pub dev_case_mode: DevCaseMode,
    /// Language code (default "en")
    pub language: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DevCaseMode {
    #[default]
    Normal,
    CamelCase,
    SnakeCase,
    KebabCase,
    PascalCase,
    Auto,
}

impl DevCaseMode {
    pub fn from_str_lenient(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "camel_case" | "camelcase" => Self::CamelCase,
            "snake_case" | "snakecase" => Self::SnakeCase,
            "kebab_case" | "kebabcase" => Self::KebabCase,
            "pascal_case" | "pascalcase" => Self::PascalCase,
            "auto" => Self::Auto,
            _ => Self::Normal,
        }
    }
}

impl Default for LanguageProfile {
    fn default() -> Self {
        Self {
            spoken_punctuation: true,
            remove_fillers: true,
            auto_capitalize: true,
            dev_case_mode: DevCaseMode::Normal,
            language: "en".to_string(),
        }
    }
}

fn sanitize_language(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(MAX_LANGUAGE_CHARS)
        .collect();
    if cleaned.is_empty() {
        "en".to_string()
    } else {
        cleaned
    }
}

impl LanguageProfile {
    /// `config_dir/Dex/language_profile.json` — deliberately the same folder
    /// the personal dictionary uses, so privacy wipe/export treat both alike.
    fn storage_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("Dex").join("language_profile.json"))
    }

    /// Load the persisted profile; a missing/corrupt file falls back to
    /// defaults instead of failing app startup.
    pub fn load() -> Self {
        match Self::storage_path() {
            Some(path) => Self::load_from(&path),
            None => Self::default(),
        }
    }

    fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str::<Self>(&json).ok())
            .map(|profile| profile.sanitized())
            .unwrap_or_default()
    }

    /// Persist the profile so the next launch keeps the user's choices.
    pub fn save(&self) -> Result<(), String> {
        match Self::storage_path() {
            Some(path) => self.save_to(&path),
            None => Err("Cannot resolve a configuration directory for the language profile".to_string()),
        }
    }

    fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create profile directory: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| format!("Cannot write language profile: {e}"))
    }

    /// Bound the language code so a huge IPC string cannot be persisted.
    pub fn sanitized(mut self) -> Self {
        self.language = sanitize_language(&self.language);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dex_profile_{tag}_{}_{}.json",
            std::process::id(),
            chrono::Utc::now().timestamp_millis()
        ))
    }

    #[test]
    fn profile_roundtrips_through_disk() {
        let path = temp_path("roundtrip");
        let profile = LanguageProfile {
            spoken_punctuation: false,
            dev_case_mode: DevCaseMode::SnakeCase,
            language: "en-gb".to_string(),
            ..Default::default()
        };
        profile.save_to(&path).unwrap();

        let loaded = LanguageProfile::load_from(&path);
        assert!(!loaded.spoken_punctuation);
        assert_eq!(loaded.dev_case_mode, DevCaseMode::SnakeCase);
        assert_eq!(loaded.language, "en-gb");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn corrupt_or_missing_profile_falls_back_to_defaults() {
        let path = temp_path("corrupt");
        std::fs::write(&path, "not json").unwrap();
        let loaded = LanguageProfile::load_from(&path);
        assert_eq!(loaded.language, "en");
        assert!(loaded.auto_capitalize);
        let _ = std::fs::remove_file(path);

        let missing = LanguageProfile::load_from(&temp_path("missing"));
        assert_eq!(missing.language, "en");
    }

    #[test]
    fn language_code_is_sanitized_and_bounded() {
        let long = LanguageProfile {
            language: format!("en-us{}\n../evil", "x".repeat(64)),
            ..Default::default()
        }
        .sanitized();
        assert!(long.language.len() <= MAX_LANGUAGE_CHARS);
        assert!(long.language.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(
            LanguageProfile {
                language: "  ".to_string(),
                ..Default::default()
            }
            .sanitized()
            .language,
            "en"
        );
    }
}
