//! Persisted application settings (confy-backed TOML in the user config dir).
//!
//! Mirrors `AppSettings` from the reference `SettingsModal.tsx`, extended with
//! a multi-provider model: `provider` id + `model` slug + optional `base_url`
//! override (see `providers.rs` for the provider registry).

use serde::{Deserialize, Serialize};

/// Application settings persisted on disk.
///
/// `#[serde(default)]` lets older configs (which carry a legacy `engine` key
/// and lack `provider`/`model`/`base_url`) still load cleanly: missing fields
/// fall back to `Default`, and the unknown `engine` key is simply ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// AI API key for the selected provider. Never leaves the machine here.
    pub api_key: String,
    /// Provider id, e.g. "openai" | "gemini" | "custom" (see `providers.rs`).
    pub provider: String,
    /// Model slug, e.g. "gpt-4o-mini" (freeform for the custom provider).
    pub model: String,
    /// Optional endpoint override; empty = provider default endpoint.
    pub base_url: String,
    /// Global hotkey string (stored; wiring is a later phase).
    pub hotkey: String,
    /// Window opacity 0.3..=1.0.
    pub window_opacity: f32,
    /// Pet size in px 80..=200.
    pub pet_size: f32,
    /// Start on system boot.
    pub auto_start: bool,
    /// Master switch for voice input (mic + offline STT).
    pub voice_enabled: bool,
    /// Speak replies aloud with Windows SAPI TTS.
    pub voice_replies: bool,
    /// Preferred SAPI voice name for TTS; empty = system default.
    pub tts_voice: String,
    /// Allow Dex to act on the system (close windows, launch apps, volume…).
    pub system_control: bool,
    /// Hotkey that toggles listening (push-to-talk).
    pub voice_hotkey: String,
    /// Voice-recognition language code (currently only "en"; drives which Vosk
    /// model is downloaded/loaded).
    pub voice_language: String,
    /// Push-to-talk style: true = hold the hotkey while speaking (release
    /// stops); false = press once to toggle listening.
    pub voice_hold_to_talk: bool,
    /// Auto-stop listening after ~4s of silence (no speech detected).
    pub voice_auto_stop: bool,
    /// Custom chat persona; empty = built-in Dex persona (`ai::DEFAULT_PERSONA`).
    pub persona: String,
    /// Enable vision & screen analysis.
    pub vision_enabled: bool,
    /// Enable safe file system exploration and editing.
    pub file_access_enabled: bool,
    /// Enable DuckDuckGo web search & URL reader.
    pub web_search_enabled: bool,
    /// Enable local long-term memory bank.
    pub memory_enabled: bool,
    /// Enable procedural sound effects.
    pub sound_effects: bool,
    /// Enable idle wandering and animations.
    pub idle_animations: bool,
    /// Active pet character skin ("wisp" or "cybercat").
    pub pet_skin: String,
    /// Autonomous desktop roaming along taskbar baseline.
    pub roam_enabled: bool,
    /// Ergonomic break reminder in minutes (0 = disabled).
    pub break_reminder_minutes: u32,
    /// Pomodoro focus sprint duration in minutes.
    pub pomodoro_work_minutes: u32,
    /// Workspace presets.
    pub workspace_presets: Vec<crate::workspace::WorkspacePreset>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            provider: "groq".to_string(),
            model: "groq/compound-mini".to_string(),
            base_url: String::new(),
            hotkey: "CmdOrCtrl+Shift+D".to_string(),
            window_opacity: 1.0,
            pet_size: 120.0,
            auto_start: true,
            voice_enabled: true,
            voice_replies: true,
            tts_voice: String::new(),
            system_control: true,
            voice_hotkey: "CmdOrCtrl+Alt+V".to_string(),
            voice_language: "en".to_string(),
            voice_hold_to_talk: false,
            voice_auto_stop: false,
            persona: String::new(),
            vision_enabled: true,
            file_access_enabled: true,
            web_search_enabled: true,
            memory_enabled: true,
            sound_effects: true,
            idle_animations: true,
            pet_skin: "wisp".to_string(),
            roam_enabled: false,
            break_reminder_minutes: 50,
            pomodoro_work_minutes: 25,
            workspace_presets: crate::workspace::default_presets(),
        }
    }
}

/// Repair stale values from older configs: unknown provider ids fall back to
/// OpenAI, and a model that isn't in the provider's list is reset to its default.
pub fn normalize(settings: &mut AppSettings) {
    settings.provider = crate::providers::normalize(&settings.provider).to_string();
    if !crate::providers::is_custom(&settings.provider) {
        let current =
            crate::providers::find(&settings.provider).expect("normalized provider is known");
        if !current.models.contains(&settings.model.as_str()) {
            settings.model = crate::providers::default_model(&settings.provider).to_string();
        }
    }
}

/// Load settings, falling back to defaults on any error (first run etc.).
pub fn load_settings() -> AppSettings {
    let mut settings = confy::load("dex-pet", None).unwrap_or_default();
    normalize(&mut settings);
    settings
}

/// Persist settings to disk. Errors are surfaced so the UI can tell the user
/// a save actually failed (previously they were silently swallowed).
pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    confy::store("dex-pet", None, settings).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Older config files carry a legacy `engine` key and no `provider`/`model`/
    /// `base_url` — they must still deserialize, falling back to the defaults.
    #[test]
    fn legacy_config_without_provider_fields_loads() {
        let old = r#"
api_key = "sk-test"
engine = "gemini"
hotkey = "CmdOrCtrl+Shift+D"
window_opacity = 0.9
pet_size = 140.0
auto_start = false
"#;
        let parsed: AppSettings = toml::from_str(old).expect("legacy config should load");
        assert_eq!(parsed.api_key, "sk-test");
        assert_eq!(parsed.provider, "groq");
        assert_eq!(parsed.model, "groq/compound-mini");
        assert_eq!(parsed.base_url, "");
        assert_eq!(parsed.hotkey, "CmdOrCtrl+Shift+D");
        assert_eq!(parsed.window_opacity, 0.9);
        assert_eq!(parsed.pet_size, 140.0);
        assert!(!parsed.auto_start);
    }

    /// New settings (incl. a custom provider config) round-trip through TOML.
    #[test]
    fn new_config_round_trips() {
        let s = AppSettings {
            api_key: "sk-custom".to_string(),
            provider: "custom".to_string(),
            model: "my-model".to_string(),
            base_url: "http://localhost:9999/v1".to_string(),
            ..Default::default()
        };
        let serialized = toml::to_string(&s).expect("serialize");
        let back: AppSettings = toml::from_str(&serialized).expect("deserialize");
        assert_eq!(back, s);
    }
}
