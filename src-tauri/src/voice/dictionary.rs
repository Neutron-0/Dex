//! Personal Dictionary Subsystem
//!
//! Provides local disk persistence for user-defined technical vocabulary, acronyms, and proper nouns.
//! Stored in `~/.dex/dictionary.json` with zero cloud egress.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PersonalDictionaryData {
    /// List of custom terms (e.g. "Kubernetes", "PostgreSQL", "Tauri")
    pub custom_terms: Vec<String>,
    /// Word replacement mappings (e.g. "vs code" -> "VS Code", "react native" -> "React Native")
    pub replacements: HashMap<String, String>,
}

#[derive(Clone)]
pub struct PersonalDictionary {
    storage_path: PathBuf,
    data: Arc<Mutex<PersonalDictionaryData>>,
}

impl Default for PersonalDictionary {
    fn default() -> Self {
        Self::new()
    }
}

impl PersonalDictionary {
    pub fn new() -> Self {
        let base_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Dex");
        let _ = fs::create_dir_all(&base_dir);
        let storage_path = base_dir.join("dictionary.json");

        let data = if storage_path.exists() {
            fs::read_to_string(&storage_path)
                .ok()
                .and_then(|json| serde_json::from_str::<PersonalDictionaryData>(&json).ok())
                .unwrap_or_default()
        } else {
            PersonalDictionaryData::default()
        };

        Self {
            storage_path,
            data: Arc::new(Mutex::new(data)),
        }
    }

    pub fn with_path(path: PathBuf) -> Self {
        let data = if path.exists() {
            fs::read_to_string(&path)
                .ok()
                .and_then(|json| serde_json::from_str::<PersonalDictionaryData>(&json).ok())
                .unwrap_or_default()
        } else {
            PersonalDictionaryData::default()
        };

        Self {
            storage_path: path,
            data: Arc::new(Mutex::new(data)),
        }
    }

    pub fn add_term(&self, term: &str) -> Result<(), String> {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            return Err("Cannot add empty dictionary term".to_string());
        }
        if trimmed.chars().count() > 128 {
            return Err("Dictionary term too long (max 128 chars)".to_string());
        }

        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        if !guard.custom_terms.iter().any(|t| t.eq_ignore_ascii_case(trimmed)) {
            // Bound the dictionary: every term is re-applied to every
            // transcript, and the file is rewritten on each change.
            const MAX_CUSTOM_TERMS: usize = 500;
            if guard.custom_terms.len() >= MAX_CUSTOM_TERMS {
                return Err(format!(
                    "Dictionary is full (max {MAX_CUSTOM_TERMS} custom terms)"
                ));
            }
            guard.custom_terms.push(trimmed.to_string());
            self.save_locked(&guard)?;
        }
        Ok(())
    }

    pub fn remove_term(&self, term: &str) -> Result<(), String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        guard.custom_terms.retain(|t| !t.eq_ignore_ascii_case(term));
        self.save_locked(&guard)?;
        Ok(())
    }

    pub fn add_replacement(&self, from: &str, to: &str) -> Result<(), String> {
        let from_key = from.trim().to_lowercase();
        // An empty "from" pattern matches at position 0 forever in
        // replace_phrase_case_insensitive (find returns (0,0) and the
        // remainder never advances) — reject it and bound both sides.
        if from_key.is_empty() {
            return Err("Replacement source must not be empty".to_string());
        }
        if from_key.chars().count() > 128 || to.chars().count() > 256 {
            return Err("Replacement too long (source ≤128 chars, replacement ≤256 chars)".to_string());
        }
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        // Bound the replacement table for the same reason as the term list.
        const MAX_REPLACEMENTS: usize = 500;
        if !guard.replacements.contains_key(&from_key)
            && guard.replacements.len() >= MAX_REPLACEMENTS
        {
            return Err(format!(
                "Replacement table is full (max {MAX_REPLACEMENTS} entries)"
            ));
        }
        guard.replacements.insert(from_key, to.trim().to_string());
        self.save_locked(&guard)?;
        Ok(())
    }

    pub fn list_terms(&self) -> Vec<String> {
        self.data.lock().map(|g| g.custom_terms.clone()).unwrap_or_default()
    }

    pub fn get_replacements(&self) -> HashMap<String, String> {
        self.data.lock().map(|g| g.replacements.clone()).unwrap_or_default()
    }

    /// Reset to an empty dictionary and persist the empty state (used by
    /// the user-data wipe so the live pipeline cannot resurrect terms).
    pub fn clear(&self) -> Result<(), String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        *guard = PersonalDictionaryData::default();
        self.save_locked(&guard)
    }

    /// Apply dictionary corrections to input text
    pub fn apply_to_text(&self, text: &str) -> String {
        let guard = match self.data.lock() {
            Ok(g) => g,
            Err(_) => return text.to_string(),
        };

        let mut result = text.to_string();

        // 1. Apply multi-word or single-word phrase replacements. Skip
        // empty patterns defensively (hand-edited dictionary files could
        // contain one; an empty needle never advances the scan).
        for (from, to) in &guard.replacements {
            if from.is_empty() {
                continue;
            }
            result = replace_phrase_case_insensitive(&result, from, to);
        }

        // 2. Apply custom proper noun casing
        for term in &guard.custom_terms {
            if term.is_empty() {
                continue;
            }
            result = replace_phrase_case_insensitive(&result, term, term);
        }

        result
    }

    fn save_locked(&self, data: &PersonalDictionaryData) -> Result<(), String> {
        if let Some(parent) = self.storage_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
        fs::write(&self.storage_path, json).map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn replace_phrase_case_insensitive(text: &str, target: &str, replacement: &str) -> String {
    // Empty needle matches at (0,0) forever — never advance. Guard here
    // as well as at insertion time.
    if target.is_empty() {
        return text.to_string();
    }
    let mut result = String::new();
    let mut remaining = text;

    while let Some((pos, end)) = crate::utils::find_case_insensitive(remaining, target) {
        let before = &remaining[..pos];
        let after = &remaining[end..];

        // Check word boundaries before and after
        let boundary_before = before.is_empty() || before.ends_with(|c: char| !c.is_alphanumeric() && c != '_');
        let boundary_after = after.is_empty() || after.starts_with(|c: char| !c.is_alphanumeric() && c != '_');

        if boundary_before && boundary_after {
            result.push_str(before);
            result.push_str(replacement);
            remaining = after;
        } else {
            result.push_str(&remaining[..end]);
            remaining = after;
        }
    }
    result.push_str(remaining);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dictionary() -> PersonalDictionary {
        let path = std::env::temp_dir().join(format!(
            "dex_dict_test_{}_{}.json",
            std::process::id(),
            chrono::Utc::now().timestamp_millis()
        ));
        PersonalDictionary::with_path(path)
    }

    #[test]
    fn empty_replacement_is_rejected_and_apply_never_hangs() {
        let dict = temp_dictionary();
        assert!(dict.add_replacement("", "x").is_err());
        assert!(dict.add_replacement("   ", "x").is_err());
        assert!(dict.add_term("").is_err());
        assert!(dict.add_term(&"t".repeat(129)).is_err());
        // A hand-edited file containing an empty key must not hang apply.
        let path = std::env::temp_dir().join(format!(
            "dex_dict_bad_{}_{}.json",
            std::process::id(),
            chrono::Utc::now().timestamp_millis()
        ));
        std::fs::write(
            &path,
            r#"{"custom_terms":[""],"replacements":{"":"boom"}}"#,
        )
        .unwrap();
        let poisoned = PersonalDictionary::with_path(path);
        assert_eq!(poisoned.apply_to_text("hello world"), "hello world");
    }

    #[test]
    fn replacements_still_apply_and_clear_resets() {
        let dict = temp_dictionary();
        dict.add_replacement("vs code", "VS Code").unwrap();
        assert_eq!(dict.apply_to_text("open vs code pls"), "open VS Code pls");
        dict.clear().unwrap();
        assert!(dict.list_terms().is_empty());
        assert!(dict.get_replacements().is_empty());
        assert_eq!(dict.apply_to_text("vs code"), "vs code");
    }

    #[test]
    fn dictionary_size_is_bounded() {
        let dict = temp_dictionary();
        for i in 0..500 {
            dict.add_term(&format!("term{i}")).expect("term within cap");
        }
        assert_eq!(dict.list_terms().len(), 500);
        assert!(
            dict.add_term("one-too-many").is_err(),
            "the term list must be capped"
        );

        let dict2 = temp_dictionary();
        for i in 0..500 {
            dict2
                .add_replacement(&format!("from{i}"), &format!("to{i}"))
                .expect("replacement within cap");
        }
        assert_eq!(dict2.get_replacements().len(), 500);
        assert!(
            dict2.add_replacement("overflow", "x").is_err(),
            "the replacement table must be capped"
        );
        // Updating an existing entry stays allowed at the cap.
        dict2.add_replacement("from0", "updated").expect("update within cap");
    }
}
