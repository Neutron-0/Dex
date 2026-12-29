//! App settings and configuration persistence (local-first Holo3.1-4B + Jarvis).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct McpServerConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Local llama-server binary path (auto-detected if `"llama-server"`).
    #[serde(default = "default_llama_binary_path")]
    pub llama_binary_path: String,
    /// Path to Holo3.1-4B Q8_0 GGUF model file.
    #[serde(default)]
    pub llama_model_path: String,
    /// Path to Holo3.1-4B mmproj vision projector GGUF file.
    #[serde(default)]
    pub llama_mmproj_path: String,
    /// Loopback port for local llama-server (`127.0.0.1:<port>`).
    #[serde(default = "default_llama_port")]
    pub llama_port: u16,
    /// Context window size for llama-server.
    #[serde(default = "default_llama_ctx_size")]
    pub llama_ctx_size: u32,
    /// GPU layers to offload (`-ngl`, default 99 for Vulkan AMD RX 6800 16GB).
    #[serde(default = "default_llama_gpu_layers")]
    pub llama_gpu_layers: i32,
    /// Logical model identifier sent to llama-server.
    #[serde(default = "default_model_name")]
    pub model: String,
    /// Computed loopback OpenAI-compatible base URL (`http://127.0.0.1:<port>/v1`).
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub persona: String,
    #[serde(default)]
    pub auto_start: bool,
    #[serde(default = "default_voice_language")]
    pub voice_language: String,
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    #[serde(default = "default_voice_hotkey")]
    pub voice_hotkey: String,
    /// Offline wake word ("Hey Dex") enabled state.
    #[serde(default = "default_true")]
    pub wake_word_enabled: bool,
    /// Mute wake word / mic listening.
    #[serde(default)]
    pub wake_word_muted: bool,
    /// Global hotkey to toggle wake word mute.
    #[serde(default = "default_wake_word_mute_hotkey")]
    pub wake_word_mute_hotkey: String,
    /// Maximum autonomy tier allowed to run without approval ("tier0" | "tier1" | "tier2").
    #[serde(default = "default_max_autonomous_tier")]
    pub max_autonomous_tier: String,
    /// Plan-approval gate: park before the first planned step until approved.
    #[serde(default)]
    pub require_plan_approval: bool,
    /// Telegram Bot Token for remote Tier-3 approvals (DPAPI-encrypted at rest, masked in DTO).
    #[serde(default)]
    pub telegram_bot_token: String,
    /// DTO-only flag: true when a Telegram bot token is stored.
    #[serde(default)]
    pub has_telegram_token: bool,
    /// Locked Telegram chat ID allowed to approve/reject risky actions.
    #[serde(default)]
    pub telegram_chat_id: String,
    /// Configured local stdio MCP servers.
    #[serde(default)]
    pub mcp_servers: Vec<McpServerConfig>,
    /// Dictation trigger mode: "hold" (hold-to-talk) or "toggle" (tap-to-toggle).
    #[serde(default = "default_dictation_trigger_mode")]
    pub dictation_trigger_mode: String,
    /// Global shortcut for "Paste last dictation".
    #[serde(default = "default_paste_last_hotkey")]
    pub paste_last_hotkey: String,
    /// Global shortcut for Command Mode (select text -> speak instruction -> replace).
    #[serde(default = "default_command_mode_hotkey")]
    pub command_mode_hotkey: String,
    /// Selected Parakeet model ("parakeet_unified_en" | "parakeet_v3").
    #[serde(default = "default_parakeet_model")]
    pub parakeet_model: String,
    /// Idle unload timeout in seconds for warm Parakeet model (0 = keep warm).
    #[serde(default)]
    pub parakeet_idle_unload_secs: u64,
    /// Optional Layer 3 Holo "Polish" rewrite (off by default until measured).
    #[serde(default)]
    pub dictation_polish_enabled: bool,
    /// Hard deadline in milliseconds for Layer 3 Polish.
    #[serde(default = "default_polish_timeout_ms")]
    pub dictation_polish_timeout_ms: u64,
    /// Dictation history retention ("off" | "day" | "week" | "month" | "forever").
    #[serde(default = "default_history_retention")]
    pub dictation_history_retention: String,
}

fn default_llama_binary_path() -> String {
    "llama-server".to_string()
}

fn default_llama_port() -> u16 {
    8080
}

fn default_llama_ctx_size() -> u32 {
    8192
}

fn default_llama_gpu_layers() -> i32 {
    99
}

fn default_model_name() -> String {
    "Holo3.1-4B".to_string()
}

fn default_base_url() -> String {
    "http://127.0.0.1:8080/v1".to_string()
}

fn default_voice_language() -> String {
    "en-us".to_string()
}

fn default_hotkey() -> String {
    "Ctrl+Shift+D".to_string()
}

fn default_voice_hotkey() -> String {
    "Ctrl+Shift+V".to_string()
}

fn default_wake_word_mute_hotkey() -> String {
    "Ctrl+Shift+M".to_string()
}

fn default_true() -> bool {
    true
}

fn default_max_autonomous_tier() -> String {
    "tier2".to_string()
}

fn default_dictation_trigger_mode() -> String {
    "hold".to_string()
}

fn default_paste_last_hotkey() -> String {
    "Ctrl+Alt+V".to_string()
}

fn default_command_mode_hotkey() -> String {
    "Ctrl+Alt+C".to_string()
}

fn default_parakeet_model() -> String {
    "parakeet_unified_en".to_string()
}

fn default_polish_timeout_ms() -> u64 {
    2500
}

fn default_history_retention() -> String {
    "week".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            llama_binary_path: default_llama_binary_path(),
            llama_model_path: String::new(),
            llama_mmproj_path: String::new(),
            llama_port: default_llama_port(),
            llama_ctx_size: default_llama_ctx_size(),
            llama_gpu_layers: default_llama_gpu_layers(),
            model: default_model_name(),
            base_url: default_base_url(),
            persona: String::new(),
            auto_start: false,
            voice_language: default_voice_language(),
            hotkey: default_hotkey(),
            voice_hotkey: default_voice_hotkey(),
            wake_word_enabled: true,
            wake_word_muted: false,
            wake_word_mute_hotkey: default_wake_word_mute_hotkey(),
            max_autonomous_tier: default_max_autonomous_tier(),
            require_plan_approval: false,
            telegram_bot_token: String::new(),
            has_telegram_token: false,
            telegram_chat_id: String::new(),
            mcp_servers: Vec::new(),
            dictation_trigger_mode: default_dictation_trigger_mode(),
            paste_last_hotkey: default_paste_last_hotkey(),
            command_mode_hotkey: default_command_mode_hotkey(),
            parakeet_model: default_parakeet_model(),
            parakeet_idle_unload_secs: 0,
            dictation_polish_enabled: false,
            dictation_polish_timeout_ms: default_polish_timeout_ms(),
            dictation_history_retention: default_history_retention(),
        }
    }
}

impl AppSettings {
    pub fn effective_base_url(&self) -> String {
        let port = if self.llama_port == 0 { 8080 } else { self.llama_port };
        format!("http://127.0.0.1:{port}/v1")
    }
}

fn settings_cache() -> &'static std::sync::RwLock<Option<AppSettings>> {
    static CACHE: std::sync::OnceLock<std::sync::RwLock<Option<AppSettings>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::RwLock::new(None))
}

pub fn invalidate_settings_cache() {
    if let Ok(mut guard) = settings_cache().write() {
        *guard = None;
    }
}

pub fn load_settings() -> AppSettings {
    if let Ok(guard) = settings_cache().read() {
        if let Some(cached) = guard.as_ref() {
            return cached.clone();
        }
    }
    let settings = load_settings_uncached();
    if let Ok(mut guard) = settings_cache().write() {
        *guard = Some(settings.clone());
    }
    settings
}

fn load_settings_uncached() -> AppSettings {
    let mut settings = if let Some(db) = crate::storage::Database::shared() {
        if let Some(json) = db.get_kv("app_settings") {
            serde_json::from_str::<AppSettings>(&json)
                .unwrap_or_else(|_| confy::load("dex-pet", "config").unwrap_or_default())
        } else {
            confy::load("dex-pet", "config").unwrap_or_default()
        }
    } else {
        confy::load("dex-pet", "config").unwrap_or_default()
    };

    // Always normalize to loopback llama-server + Holo3.1-4B.
    if settings.llama_port == 0 {
        settings.llama_port = default_llama_port();
    }
    if settings.llama_ctx_size == 0 {
        settings.llama_ctx_size = default_llama_ctx_size();
    }
    if settings.llama_binary_path.trim().is_empty() {
        settings.llama_binary_path = default_llama_binary_path();
    }
    if settings.model.trim().is_empty() || settings.model.contains("llama-3.3") || settings.model.contains("gpt-") {
        settings.model = default_model_name();
    }
    settings.base_url = settings.effective_base_url();

    // Decrypt stored Telegram bot token in memory only.
    settings.telegram_bot_token = decrypt_secret(&settings.telegram_bot_token);
    settings.has_telegram_token = !settings.telegram_bot_token.trim().is_empty();

    crate::computer_use::set_active_max_tier(crate::computer_use::AutonomyTier::parse_setting(
        &settings.max_autonomous_tier,
    ));

    settings
}

const DPAPI_PREFIX: &str = "dpapi:";

#[cfg(windows)]
fn dpapi_protect(plain: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plain.len()).ok()?,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok.is_err() || output.pbData.is_null() {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let out = slice.to_vec();
    unsafe {
        let _ = LocalFree(windows::Win32::Foundation::HLOCAL(
            output.pbData as *mut _,
        ));
    }
    Some(out)
}

#[cfg(not(windows))]
fn dpapi_protect(_plain: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(windows)]
fn dpapi_unprotect(cipher: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(cipher.len()).ok()?,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok.is_err() || output.pbData.is_null() {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let out = slice.to_vec();
    unsafe {
        let _ = LocalFree(windows::Win32::Foundation::HLOCAL(
            output.pbData as *mut _,
        ));
    }
    Some(out)
}

#[cfg(not(windows))]
fn dpapi_unprotect(_cipher: &[u8]) -> Option<Vec<u8>> {
    None
}

fn encrypt_secret(plain: &str) -> String {
    use base64::Engine;
    let trimmed = plain.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with(DPAPI_PREFIX) {
        return trimmed.to_string();
    }
    match dpapi_protect(trimmed.as_bytes()) {
        Some(blob) => format!(
            "{DPAPI_PREFIX}{}",
            base64::engine::general_purpose::STANDARD.encode(blob)
        ),
        None => String::new(),
    }
}

fn decrypt_secret(stored: &str) -> String {
    use base64::Engine;
    let trimmed = stored.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let Some(encoded) = trimmed.strip_prefix(DPAPI_PREFIX) else {
        return trimmed.to_string();
    };
    let Ok(blob) = base64::engine::general_purpose::STANDARD.decode(encoded) else {
        return String::new();
    };
    match dpapi_unprotect(&blob) {
        Some(bytes) => String::from_utf8_lossy(&bytes).trim().to_string(),
        None => String::new(),
    }
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let mut merged = settings.clone();
    let existing = load_settings();

    if merged.telegram_bot_token.trim().is_empty() {
        merged.telegram_bot_token = existing.telegram_bot_token.clone();
    }
    merged.has_telegram_token = !merged.telegram_bot_token.trim().is_empty();
    merged.base_url = merged.effective_base_url();
    if merged.model.trim().is_empty() {
        merged.model = default_model_name();
    }

    let max_tier_setting = merged.max_autonomous_tier.clone();

    let mut encrypted = merged;
    encrypted.telegram_bot_token = encrypt_secret(&encrypted.telegram_bot_token);

    let mut db_error: Option<String> = None;
    if let Some(db) = crate::storage::Database::shared() {
        match serde_json::to_string(&encrypted) {
            Ok(json) => {
                if let Err(e) = db.set_kv("app_settings", &json) {
                    db_error = Some(format!("Failed to persist settings: {e}"));
                }
            }
            Err(e) => db_error = Some(format!("Failed to serialize settings: {e}")),
        }
    }
    let confy_result = confy::store("dex-pet", "config", &encrypted).map_err(|e| e.to_string());
    if let Some(e) = db_error {
        return Err(e);
    }
    confy_result?;

    invalidate_settings_cache();
    crate::computer_use::set_active_max_tier(crate::computer_use::AutonomyTier::parse_setting(
        &max_tier_setting,
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_target_local_holo_llama_server() {
        let s = AppSettings::default();
        assert_eq!(s.model, "Holo3.1-4B");
        assert_eq!(s.llama_port, 8080);
        assert_eq!(s.effective_base_url(), "http://127.0.0.1:8080/v1");
        assert!(s.wake_word_enabled);
        assert!(!s.wake_word_muted);
    }

    #[test]
    fn legacy_cloud_settings_json_deserializes_to_local_holo() {
        let legacy = r#"{"provider":"groq","model":"llama-3.3-70b-versatile","api_key":"gsk_old","base_url":"https://api.groq.com/openai/v1"}"#;
        let parsed: AppSettings = serde_json::from_str(legacy).expect("legacy JSON must deserialize");
        assert_eq!(parsed.effective_base_url(), "http://127.0.0.1:8080/v1");
        assert_eq!(parsed.llama_port, 8080);
    }
}
