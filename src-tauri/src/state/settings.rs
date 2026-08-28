//! App settings and configuration persistence

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub provider: String,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    pub persona: String,
    pub auto_start: bool,
    pub voice_language: String,
    pub hotkey: String,
    pub voice_hotkey: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            provider: "openai".to_string(),
            model: "gpt-4o-mini".to_string(),
            api_key: String::new(),
            base_url: String::new(),
            persona: String::new(),
            auto_start: false,
            voice_language: "en-us".to_string(),
            hotkey: "Ctrl+Shift+D".to_string(),
            voice_hotkey: "Ctrl+Shift+V".to_string(),
        }
    }
}

pub fn load_settings() -> AppSettings {
    if let Ok(db) = crate::storage::Database::open_default() {
        if let Some(json) = db.get_kv("app_settings") {
            if let Ok(s) = serde_json::from_str::<AppSettings>(&json) {
                return s;
            }
        }
    }
    confy::load("dex-pet", "config").unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    if let Ok(db) = crate::storage::Database::open_default() {
        if let Ok(json) = serde_json::to_string(settings) {
            let _ = db.set_kv("app_settings", &json);
        }
    }
    confy::store("dex-pet", "config", settings).map_err(|e| e.to_string())
}
