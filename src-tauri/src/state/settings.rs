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
    confy::load("dex-pet", "config").unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    confy::store("dex-pet", "config", settings).map_err(|e| e.to_string())
}
