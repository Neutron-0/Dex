//! App settings and configuration persistence

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ProviderConfig {
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub default_model: String,
    #[serde(default)]
    pub script_model: String,
    #[serde(default)]
    pub vision_model: String,
    #[serde(default)]
    pub research_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub provider: String,
    pub model: String,
    #[serde(default)]
    pub script_model: String,
    #[serde(default)]
    pub vision_model: String,
    #[serde(default)]
    pub research_model: String,
    pub api_key: String,
    pub base_url: String,
    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,
    pub persona: String,
    pub auto_start: bool,
    pub voice_language: String,
    pub hotkey: String,
    pub voice_hotkey: String,
    #[serde(default = "default_laya_enabled")]
    pub laya_enabled: bool,
    #[serde(default = "default_laya_endpoint")]
    pub laya_endpoint: String,
    #[serde(default = "default_laya_threshold")]
    pub laya_confidence_threshold: f32,
}

fn default_laya_enabled() -> bool {
    true
}

fn default_laya_endpoint() -> String {
    "http://127.0.0.1:8000/api/decide".to_string()
}

fn default_laya_threshold() -> f32 {
    0.80
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut providers = HashMap::new();
        providers.insert(
            "groq".to_string(),
            ProviderConfig {
                api_key: String::new(),
                base_url: "https://api.groq.com/openai/v1".to_string(),
                default_model: "llama-3.3-70b-versatile".to_string(),
                script_model: "llama-3.3-70b-versatile".to_string(),
                vision_model: "llama-3.2-11b-vision-preview".to_string(),
                research_model: "llama-3.3-70b-versatile".to_string(),
            },
        );
        providers.insert(
            "openrouter".to_string(),
            ProviderConfig {
                api_key: String::new(),
                base_url: "https://openrouter.ai/api/v1".to_string(),
                default_model: "meta-llama/llama-3.3-70b-instruct".to_string(),
                script_model: "anthropic/claude-3.5-sonnet".to_string(),
                vision_model: "google/gemini-2.0-flash-exp:free".to_string(),
                research_model: "deepseek/deepseek-r1".to_string(),
            },
        );
        providers.insert(
            "nvidia".to_string(),
            ProviderConfig {
                api_key: String::new(),
                base_url: "https://integrate.api.nvidia.com/v1".to_string(),
                default_model: "meta/llama-3.3-70b-instruct".to_string(),
                script_model: "meta/llama-3.3-70b-instruct".to_string(),
                vision_model: "nvidia/neva-22b".to_string(),
                research_model: "deepseek-ai/deepseek-r1".to_string(),
            },
        );
        providers.insert(
            "grok".to_string(),
            ProviderConfig {
                api_key: String::new(),
                base_url: "https://api.x.ai/v1".to_string(),
                default_model: "grok-2".to_string(),
                script_model: "grok-2".to_string(),
                vision_model: "grok-2-vision-1212".to_string(),
                research_model: "grok-2".to_string(),
            },
        );
        providers.insert(
            "gemini".to_string(),
            ProviderConfig {
                api_key: String::new(),
                base_url: "https://generativelanguage.googleapis.com/v1beta/openai".to_string(),
                default_model: "gemini-2.0-flash".to_string(),
                script_model: "gemini-2.0-flash-thinking-exp".to_string(),
                vision_model: "gemini-2.0-flash".to_string(),
                research_model: "gemini-2.0-pro-exp-02-05".to_string(),
            },
        );
        providers.insert(
            "deepseek".to_string(),
            ProviderConfig {
                api_key: String::new(),
                base_url: "https://api.deepseek.com/v1".to_string(),
                default_model: "deepseek-chat".to_string(),
                script_model: "deepseek-reasoner".to_string(),
                vision_model: "deepseek-chat".to_string(),
                research_model: "deepseek-reasoner".to_string(),
            },
        );

        Self {
            provider: "groq".to_string(),
            model: "llama-3.3-70b-versatile".to_string(),
            script_model: "llama-3.3-70b-versatile".to_string(),
            vision_model: "llama-3.2-11b-vision-preview".to_string(),
            research_model: "llama-3.3-70b-versatile".to_string(),
            api_key: String::new(),
            base_url: "https://api.groq.com/openai/v1".to_string(),
            providers,
            persona: String::new(),
            auto_start: false,
            voice_language: "en-us".to_string(),
            hotkey: "Ctrl+Shift+D".to_string(),
            voice_hotkey: "Ctrl+Shift+V".to_string(),
            laya_enabled: true,
            laya_endpoint: default_laya_endpoint(),
            laya_confidence_threshold: default_laya_threshold(),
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

    // Auto-migrate broken, invalid or deprecated default model slugs
    if settings.model == "groq/compound-mini" || settings.model == "compound-mini" {
        settings.model = "llama-3.3-70b-versatile".to_string();
    }
    if settings.model == "openrouter/auto" || settings.model == "auto" {
        settings.model = "meta-llama/llama-3.3-70b-instruct".to_string();
    }
    if settings.provider.to_lowercase() == "groq" {
        if let Some(stripped) = settings.model.strip_prefix("groq/") {
            settings.model = stripped.to_string();
        }
        if settings.model.trim().is_empty() {
            settings.model = "llama-3.3-70b-versatile".to_string();
        }
    } else if settings.provider.to_lowercase() == "gemini" {
        if let Some(stripped) = settings.model.strip_prefix("models/") {
            settings.model = stripped.to_string();
        }
        if settings.model.trim().is_empty() {
            settings.model = "gemini-2.0-flash".to_string();
        }
    } else if settings.provider.to_lowercase() == "openrouter" && settings.model.trim().is_empty() {
        settings.model = "meta-llama/llama-3.3-70b-instruct".to_string();
    }

    if settings.script_model.trim().is_empty() {
        settings.script_model = "llama-3.3-70b-versatile".to_string();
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
