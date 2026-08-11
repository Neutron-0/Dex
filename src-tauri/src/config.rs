//! Persisted application settings — ported from the egui version.
//!
//! Uses `confy` for disk persistence instead of eframe's `set_value`.
//! All fields derive serde `default` so older save files load cleanly.

use serde::{Deserialize, Serialize};

/// System prompt describing the pet's persona and tool-calling contract.
const SYSTEM_PROMPT: &str = r#"You are a friendly desktop companion pet running on Windows.
You can help the user by launching programs, killing processes, and reading the
active window. When you need to act on the OS, reply with EXACTLY ONE JSON object
matching one of the following schemas and nothing else:

{"action":"launch","target":"notepad.exe"}
{"action":"kill","target":"chrome.exe"}
{"action":"get_active_window"}

Otherwise reply naturally as the pet."#;

/// Which engine the pet uses to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EngineMode {
    #[default]
    CloudApi,
    #[allow(dead_code)]
    Local,
}

/// Whether streaming is enabled for a given engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StreamingMode {
    Off,
    #[default]
    CloudOnly,
    LocalOnly,
    Both,
}

impl StreamingMode {
    pub fn allows(&self, engine: EngineMode) -> bool {
        match self {
            StreamingMode::Off => false,
            StreamingMode::CloudOnly => engine == EngineMode::CloudApi,
            StreamingMode::LocalOnly => engine == EngineMode::Local,
            StreamingMode::Both => true,
        }
    }
}

/// UI language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Zh,
}

impl Default for Lang {
    fn default() -> Self {
        match std::env::var("LANG").or_else(|_| std::env::var("LC_ALL")).as_deref() {
            Ok(s) if s.to_ascii_lowercase().starts_with("zh") => Lang::Zh,
            _ => Lang::En,
        }
    }
}

/// The full persisted configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub engine_mode: EngineMode,
    pub api_base_url: String,
    pub api_key: String,
    pub api_model_name: String,
    pub local_model_path: Option<String>,
    pub system_prompt: String,
    pub pet_name: String,
    pub pet_color: [u8; 3],
    pub accent: [u8; 3],
    pub persona_extra: String,
    pub streaming_mode: StreamingMode,
    pub auto_idle: bool,
    pub lang: Lang,
    pub auto_react: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine_mode: EngineMode::CloudApi,
            api_base_url: "https://api.groq.com/openai/v1".to_string(),
            api_key: String::new(),
            api_model_name: "groq/compound-mini".to_string(),
            local_model_path: None,
            system_prompt: SYSTEM_PROMPT.to_string(),
            pet_name: "Cloudling".to_string(),
            pet_color: [255, 140, 90],
            accent: [90, 170, 255],
            persona_extra: String::new(),
            streaming_mode: StreamingMode::Both,
            auto_idle: true,
            lang: Lang::default(),
            auto_react: true,
        }
    }
}

impl Settings {
    /// Whether the current mode has everything needed to actually run.
    pub fn is_configured(&self) -> bool {
        match self.engine_mode {
            EngineMode::CloudApi => !self.api_key.trim().is_empty(),
            EngineMode::Local => self.local_model_path.is_some(),
        }
    }

    /// The full effective system prompt (base persona + optional user suffix).
    pub fn effective_system_prompt(&self) -> String {
        let extra = self.persona_extra.trim();
        if extra.is_empty() {
            self.system_prompt.clone()
        } else {
            format!("{}\n\nUser persona notes:\n{extra}", self.system_prompt)
        }
    }

    /// Load settings from disk via confy.
    pub fn load() -> Self {
        confy::load("rust-desk-pet", None).unwrap_or_default()
    }

    /// Save settings to disk via confy.
    pub fn save(&self) -> Result<(), confy::ConfyError> {
        confy::store("rust-desk-pet", None, self)
    }
}
