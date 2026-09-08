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

        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        if !guard.custom_terms.iter().any(|t| t.eq_ignore_ascii_case(trimmed)) {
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
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        guard.replacements.insert(from.trim().to_lowercase(), to.trim().to_string());
        self.save_locked(&guard)?;
        Ok(())
    }

    pub fn list_terms(&self) -> Vec<String> {
        self.data.lock().map(|g| g.custom_terms.clone()).unwrap_or_default()
    }

    pub fn get_replacements(&self) -> HashMap<String, String> {
        self.data.lock().map(|g| g.replacements.clone()).unwrap_or_default()
    }

    /// Apply dictionary corrections to input text
    pub fn apply_to_text(&self, text: &str) -> String {
        let guard = match self.data.lock() {
            Ok(g) => g,
            Err(_) => return text.to_string(),
        };

        let mut result = text.to_string();

        // 1. Apply multi-word or single-word phrase replacements
        for (from, to) in &guard.replacements {
            result = replace_phrase_case_insensitive(&result, from, to);
        }

        // 2. Apply custom proper noun casing
        for term in &guard.custom_terms {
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
    let target_lower = target.to_lowercase();
    let mut result = String::new();
    let mut remaining = text;

    while let Some(pos) = remaining.to_lowercase().find(&target_lower) {
        let before = &remaining[..pos];
        let matched = &remaining[pos..pos + target.len()];
        let after = &remaining[pos + target.len()..];

        // Check word boundaries before and after
        let boundary_before = before.is_empty() || before.ends_with(|c: char| !c.is_alphanumeric() && c != '_');
        let boundary_after = after.is_empty() || after.starts_with(|c: char| !c.is_alphanumeric() && c != '_');

        if boundary_before && boundary_after {
            result.push_str(before);
            result.push_str(replacement);
            remaining = after;
        } else {
            result.push_str(&remaining[..pos + matched.len()]);
            remaining = after;
        }
    }
    result.push_str(remaining);
    result
}
