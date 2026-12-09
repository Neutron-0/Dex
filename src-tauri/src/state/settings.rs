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
    /// Low-latency conversational model ("fast responses" role).
    #[serde(default)]
    pub fast_model: String,
    /// Speech-to-text model (e.g. a Whisper model discovered from the provider catalogue).
    #[serde(default)]
    pub transcription_model: String,
    /// Cloud text-to-speech model, when the provider offers one. Local TTS is configured separately.
    #[serde(default)]
    pub tts_model: String,
    /// Embedding model, when the provider offers one.
    #[serde(default)]
    pub embedding_model: String,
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
    /// Low-latency conversational model ("fast responses" role).
    #[serde(default)]
    pub fast_model: String,
    /// Speech-to-text model assignment (discovered from provider catalogue).
    #[serde(default)]
    pub transcription_model: String,
    /// Cloud TTS model assignment (local TTS engine is configured in voice settings).
    #[serde(default)]
    pub tts_model: String,
    /// Embedding model assignment.
    #[serde(default)]
    pub embedding_model: String,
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
                fast_model: String::new(),
                transcription_model: String::new(),
                tts_model: String::new(),
                embedding_model: String::new(),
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
                fast_model: String::new(),
                transcription_model: String::new(),
                tts_model: String::new(),
                embedding_model: String::new(),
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
                fast_model: String::new(),
                transcription_model: String::new(),
                tts_model: String::new(),
                embedding_model: String::new(),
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
                fast_model: String::new(),
                transcription_model: String::new(),
                tts_model: String::new(),
                embedding_model: String::new(),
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
                fast_model: String::new(),
                transcription_model: String::new(),
                tts_model: String::new(),
                embedding_model: String::new(),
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
                fast_model: String::new(),
                transcription_model: String::new(),
                tts_model: String::new(),
                embedding_model: String::new(),
            },
        );

        Self {
            provider: "groq".to_string(),
            model: "llama-3.3-70b-versatile".to_string(),
            script_model: "llama-3.3-70b-versatile".to_string(),
            vision_model: "llama-3.2-11b-vision-preview".to_string(),
            research_model: "llama-3.3-70b-versatile".to_string(),
            fast_model: String::new(),
            transcription_model: String::new(),
            tts_model: String::new(),
            embedding_model: String::new(),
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
    let mut settings = if let Some(db) = crate::storage::Database::shared() {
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
    migrate_groq_key_stored_under_xai(&mut settings);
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

/// A Groq API key (`gsk_…`) stored under the xAI/Grok provider sends every
/// request to api.x.ai, which rejects it — the classic "key never validates"
/// state. Detect it deterministically, move the credential to the Groq
/// provider config, and point the active provider/model at Groq-compatible
/// values. An xAI model slug (`grok-…`) cannot run on the Groq endpoint, so
/// it is replaced by the Groq default/script selection.
pub fn migrate_groq_key_stored_under_xai(settings: &mut AppSettings) {
    let provider_lower = settings.provider.to_lowercase();
    if provider_lower != "grok" && provider_lower != "xai" {
        return;
    }
    if !settings.api_key.trim().starts_with("gsk_") {
        return;
    }

    let groq_cfg = settings.providers.entry("groq".to_string()).or_default();
    if groq_cfg.api_key.trim().is_empty() {
        groq_cfg.api_key = settings.api_key.clone();
    }
    if groq_cfg.base_url.trim().is_empty() {
        groq_cfg.base_url = "https://api.groq.com/openai/v1".to_string();
    }
    let groq_key = groq_cfg.api_key.clone();
    let groq_base = groq_cfg.base_url.clone();
    let groq_default = groq_cfg.default_model.clone();

    settings.provider = "groq".to_string();
    settings.api_key = groq_key;
    settings.base_url = groq_base;

    if settings.model.trim().to_lowercase().starts_with("grok") {
        let trimmed = groq_default.trim();
        let candidate = trimmed.strip_prefix("groq/").unwrap_or(trimmed).trim().to_string();
        settings.model = if candidate.is_empty() || candidate == "compound-mini" {
            let script_trimmed = settings.script_model.trim();
            let script = script_trimmed.strip_prefix("groq/").unwrap_or(script_trimmed).trim().to_string();
            if script.is_empty() {
                "llama-3.3-70b-versatile".to_string()
            } else {
                script
            }
        } else {
            candidate
        };
    }
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    if let Some(db) = crate::storage::Database::shared() {
        if let Ok(json) = serde_json::to_string(settings) {
            let _ = db.set_kv("app_settings", &json);
        }
    }
    confy::store("dex-pet", "config", settings).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groq_key_under_xai_migrates_to_groq_provider() {
        let mut settings = AppSettings {
            provider: "grok".to_string(),
            model: "grok-2".to_string(),
            script_model: "llama-3.3-70b-versatile".to_string(),
            api_key: "gsk_testvalue".to_string(),
            base_url: "https://api.x.ai/v1".to_string(),
            ..Default::default()
        };
        if let Some(groq) = settings.providers.get_mut("groq") {
            groq.default_model = "groq/compound-mini".to_string();
        }
        migrate_groq_key_stored_under_xai(&mut settings);
        assert_eq!(settings.provider, "groq");
        assert_eq!(settings.base_url, "https://api.groq.com/openai/v1");
        assert_eq!(settings.api_key, "gsk_testvalue");
        assert_eq!(settings.model, "llama-3.3-70b-versatile");
        assert_eq!(settings.providers.get("groq").unwrap().api_key, "gsk_testvalue");
    }

    #[test]
    fn xai_key_under_xai_is_untouched() {
        let mut settings = AppSettings {
            provider: "grok".to_string(),
            model: "grok-2".to_string(),
            api_key: "xai-realvalue".to_string(),
            base_url: "https://api.x.ai/v1".to_string(),
            ..Default::default()
        };
        migrate_groq_key_stored_under_xai(&mut settings);
        assert_eq!(settings.provider, "grok");
        assert_eq!(settings.model, "grok-2");
    }
}
