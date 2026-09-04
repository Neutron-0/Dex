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
            provider: "groq".to_string(),
            model: "groq/compound-mini".to_string(),
            api_key: String::new(),
            base_url: "https://api.groq.com/openai/v1".to_string(),
            persona: String::new(),
            auto_start: false,
            voice_language: "en-us".to_string(),
            hotkey: "Ctrl+Shift+D".to_string(),
            voice_hotkey: "Ctrl+Shift+V".to_string(),
        }
    }
}

pub fn load_settings() -> AppSettings {
    let mut settings = if let Ok(db) = crate::storage::Database::open_default() {
        if let Some(json) = db.get_kv("app_settings") {
            if let Ok(s) = serde_json::from_str::<AppSettings>(&json) {
                s
            } else {
                confy::load("dex-pet", "config").unwrap_or_default()
            }
        } else {
            confy::load("dex-pet", "config").unwrap_or_default()
        }
    } else {
        confy::load("dex-pet", "config").unwrap_or_default()
    };

    if settings.api_key.trim().is_empty() {
        if let Ok(env_key) = std::env::var("GROQ_API_KEY") {
            if !env_key.trim().is_empty() {
                settings.api_key = env_key.trim().to_string();
            }
        }
    }

    if settings.provider.to_lowercase() == "groq" && (settings.model.is_empty() || settings.model == "llama-3.3-70b-versatile") {
        settings.model = "groq/compound-mini".to_string();
    }

    settings
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    if let Ok(db) = crate::storage::Database::open_default() {
        if let Ok(json) = serde_json::to_string(settings) {
            let _ = db.set_kv("app_settings", &json);
        }
    }
    confy::store("dex-pet", "config", settings).map_err(|e| e.to_string())
}
