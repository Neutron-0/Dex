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
    /// DTO-only flag: true when a key is stored. The real key is never
    /// serialized to the frontend (see commands::settings::get_app_settings).
    #[serde(default)]
    pub has_api_key: bool,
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
    /// DTO-only flag: true when a key is stored (never the key itself).
    #[serde(default)]
    pub has_api_key: bool,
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
    /// Maximum autonomy tier allowed to run without approval ("tier0" |
    /// "tier1" | "tier2"). Tier 3/4 always require approval/blocking.
    #[serde(default = "default_max_autonomous_tier")]
    pub max_autonomous_tier: String,
    /// Plan-approval gate: park before the first planned step until the
    /// user approves the whole plan. Default off (per-step approvals and
    /// dry-run previews already exist).
    #[serde(default)]
    pub require_plan_approval: bool,
}

fn default_max_autonomous_tier() -> String {
    "tier2".to_string()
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
                has_api_key: false,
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
                has_api_key: false,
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
                has_api_key: false,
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
                has_api_key: false,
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
                has_api_key: false,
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
                has_api_key: false,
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
            has_api_key: false,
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
            max_autonomous_tier: default_max_autonomous_tier(),
            require_plan_approval: false,
        }
    }
}

/// Adopt `GROQ_API_KEY` only when the active provider is Groq. A Groq key is
/// scoped to api.groq.com; sending it to any other provider's endpoint is a
/// guaranteed 401 and, worse, leaks the credential to a third party.
fn apply_groq_env_key(settings: &mut AppSettings, env_key: Option<String>) {
    if !settings.api_key.trim().is_empty() {
        return;
    }
    if !settings.provider.eq_ignore_ascii_case("groq") {
        return;
    }
    if let Some(key) = env_key {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            settings.api_key = trimmed.to_string();
        }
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
    if std::env::var_os("GROQ_API_KEY").is_none() {
        if let Ok(guard) = settings_cache().read() {
            if let Some(cached) = guard.as_ref() {
                return cached.clone();
            }
        }
    }
    let settings = load_settings_uncached();
    if std::env::var_os("GROQ_API_KEY").is_none() {
        if let Ok(mut guard) = settings_cache().write() {
            *guard = Some(settings.clone());
        }
    }
    settings
}

fn load_settings_uncached() -> AppSettings {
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

    // Keys are encrypted at rest (DPAPI); restore plaintext in memory only.
    map_api_keys(&mut settings, decrypt_api_key);

    apply_groq_env_key(&mut settings, std::env::var("GROQ_API_KEY").ok());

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

    // NOTE: script_model is intentionally NOT force-filled here. It used to
    // be defaulted to Groq's slug for every provider, which shadowed the
    // provider-aware Heavy defaults in llm.rs for non-Groq providers
    // (DeepSeek/custom users got llama-3.3 sent to their endpoint -> 404).
    // Empty means "unassigned" and llm.rs resolves provider defaults.

    settings.has_api_key = !settings.api_key.trim().is_empty();
    for cfg in settings.providers.values_mut() {
        cfg.has_api_key = !cfg.api_key.trim().is_empty();
    }

    // Keep the process-wide autonomy ceiling in sync with persisted settings
    // (startup and every reload). Unknown/legacy values fall back to tier2.
    crate::computer_use::set_active_max_tier(crate::computer_use::AutonomyTier::parse_setting(
        &settings.max_autonomous_tier,
    ));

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
    // The top-level key is the active field the Settings UI binds and saves;
    // the per-provider snapshot can hold a stale duplicate (verified live:
    // top-level key authenticated, providers.groq duplicate returned 401).
    // During this migration the top-level Groq key therefore wins.
    groq_cfg.api_key = settings.api_key.clone();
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

/// Prefix marking a DPAPI-encrypted API key at rest (`dpapi:v1:<base64>`).
const DPAPI_PREFIX: &str = "dpapi:v1:";
const DPAPI_ENTROPY: &[u8] = b"DexAppSettingsV1";

fn dpapi_protect(plain: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let mut entropy = DPAPI_ENTROPY.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            windows::core::PCWSTR::null(),
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok.is_err() || out_blob.pbData.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(windows::Win32::Foundation::HLOCAL(out_blob.pbData as *mut core::ffi::c_void));
    }
    Some(bytes)
}

fn dpapi_unprotect(blob: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let mut entropy = DPAPI_ENTROPY.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: blob.len() as u32,
        pbData: blob.as_ptr() as *mut u8,
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok.is_err() || out_blob.pbData.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(windows::Win32::Foundation::HLOCAL(out_blob.pbData as *mut core::ffi::c_void));
    }
    Some(bytes)
}

/// Encrypt an API key for storage. Empty values stay empty. Encryption
/// failure fails closed: the key is dropped (user re-enters it) rather
/// than silently persisted as plaintext.
pub fn encrypt_api_key(key: &str) -> String {
    use base64::Engine;
    if key.is_empty() || key.starts_with(DPAPI_PREFIX) {
        return key.to_string();
    }
    match dpapi_protect(key.as_bytes()) {
        Some(blob) => format!("{}{}", DPAPI_PREFIX, base64::engine::general_purpose::STANDARD.encode(blob)),
        None => {
            log::error!(target: "settings", "DPAPI encryption failed; refusing to store API key in plaintext (key dropped)");
            String::new()
        }
    }
}

/// Decrypt an API key read from storage. Legacy plaintext (no prefix) is
/// returned as-is; an undecryptable DPAPI blob yields empty (surfacing as
/// "not configured") instead of leaking ciphertext as a usable key.
pub fn decrypt_api_key(stored: &str) -> String {
    use base64::Engine;
    let Some(encoded) = stored.strip_prefix(DPAPI_PREFIX) else {
        return stored.to_string();
    };
    let Ok(blob) = base64::engine::general_purpose::STANDARD.decode(encoded) else {
        return String::new();
    };
    match dpapi_unprotect(&blob) {
        Some(bytes) => String::from_utf8_lossy(&bytes).trim().to_string(),
        None => String::new(),
    }
}

fn map_api_keys(settings: &mut AppSettings, f: fn(&str) -> String) {
    settings.api_key = f(&settings.api_key);
    for cfg in settings.providers.values_mut() {
        cfg.api_key = f(&cfg.api_key);
    }
}

/// Case-insensitive lookup of a provider snapshot.
fn provider_snapshot<'a>(
    providers: &'a HashMap<String, ProviderConfig>,
    provider: &str,
) -> Option<&'a ProviderConfig> {
    providers.get(provider).or_else(|| {
        providers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(provider))
            .map(|(_, cfg)| cfg)
    })
}

/// Resolve the API key for the active provider.
///
/// The IPC DTO masks stored keys, so an empty `api_key` means "use the
/// stored key" — but only for the provider it was stored under. A
/// provider switch must never carry the previous provider's credential
/// into the new provider's endpoint: sending a Groq key to api.x.ai
/// leaks it to a third party and fails every request. When the provider
/// changed, only that provider's own stored key may be adopted.
fn resolve_active_api_key(merged: &AppSettings, existing: &AppSettings) -> String {
    let pasted = merged.api_key.trim();
    if !pasted.is_empty() {
        return pasted.to_string();
    }
    let provider = merged.provider.trim();
    if provider.is_empty() {
        return String::new();
    }
    if let Some(cfg) = provider_snapshot(&merged.providers, provider) {
        let key = cfg.api_key.trim();
        if !key.is_empty() {
            return key.to_string();
        }
    }
    let provider_changed = !provider.eq_ignore_ascii_case(existing.provider.trim());
    if provider_changed {
        // Only the new provider's own stored key is eligible.
        if let Some(cfg) = provider_snapshot(&existing.providers, provider) {
            let key = cfg.api_key.trim();
            if !key.is_empty() {
                return key.to_string();
            }
        }
        return String::new();
    }
    // Same provider as before: the stored top-level key still applies.
    existing.api_key.trim().to_string()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    // Preserve-on-empty: the IPC DTO masks stored keys (api_key arrives
    // empty when untouched), so an empty field means "keep the stored
    // key", never "clear it". A user who wants to replace a key pastes a
    // new one; there is deliberately no clear-via-empty path.
    let mut merged = settings.clone();
    let existing = load_settings();
    for (name, cfg) in merged.providers.iter_mut() {
        if cfg.api_key.trim().is_empty() {
            if let Some(old) = existing.providers.get(name) {
                if !old.api_key.trim().is_empty() {
                    cfg.api_key = old.api_key.clone();
                }
            }
        }
    }
    // Resolve the active key without crossing provider boundaries: the
    // previous provider's credential must not follow a provider switch.
    merged.api_key = resolve_active_api_key(&merged, &existing);
    // Keep the active provider's snapshot in sync with the resolved key so
    // switching away and back does not resurrect a stale credential.
    let provider = merged.provider.trim().to_lowercase();
    if !provider.is_empty() && !merged.api_key.trim().is_empty() {
        let snapshot_key = merged
            .providers
            .keys()
            .find(|name| name.eq_ignore_ascii_case(&provider))
            .cloned()
            .unwrap_or_else(|| provider.clone());
        let entry = merged.providers.entry(snapshot_key).or_default();
        entry.api_key = merged.api_key.clone();
    }
    merged.has_api_key = !merged.api_key.trim().is_empty();
    for cfg in merged.providers.values_mut() {
        cfg.has_api_key = !cfg.api_key.trim().is_empty();
    }

    // Capture the ceiling now, but apply it only after persistence succeeds
    // (below): applying first meant a failed save still changed this
    // session's autonomy while the UI reported "not saved".
    let max_tier_setting = merged.max_autonomous_tier.clone();

    let mut encrypted = merged;
    map_api_keys(&mut encrypted, encrypt_api_key);

    // The SQLite row is authoritative (load_settings prefers it over the
    // confy mirror). A failed DB write that is swallowed would leave the
    // previous settings in charge while the UI reports success.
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

    // Apply immediately (no restart) so tightening autonomy affects the very
    // next tool dispatch in this session — but only once the value is
    // durably stored, so RAM never diverges from disk on a failed save.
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
            // Stale invalid duplicate in the per-provider snapshot: the
            // top-level active key must win (verified live 2026-12-09).
            groq.api_key = "gsk_staleinvalid".to_string();
        }
        migrate_groq_key_stored_under_xai(&mut settings);
        assert_eq!(settings.provider, "groq");
        assert_eq!(settings.base_url, "https://api.groq.com/openai/v1");
        assert_eq!(settings.api_key, "gsk_testvalue");
        assert_eq!(settings.model, "llama-3.3-70b-versatile");
        assert_eq!(settings.providers.get("groq").unwrap().api_key, "gsk_testvalue");
    }

    #[test]
    fn dpapi_key_roundtrip_and_legacy_plaintext() {
        let plain = "gsk_testvalue123";
        let encrypted = encrypt_api_key(plain);
        assert!(encrypted.starts_with("dpapi:v1:"), "key must be encrypted at rest");
        assert!(!encrypted.contains(plain));
        assert_eq!(decrypt_api_key(&encrypted), plain);
        // Legacy plaintext remains readable (migration path).
        assert_eq!(decrypt_api_key(plain), plain);
        assert_eq!(encrypt_api_key(""), "");
        assert_eq!(decrypt_api_key("dpapi:v1:not-base64!!!"), "");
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

    #[test]
    fn groq_env_key_never_leaks_to_another_provider() {
        // Groq credential must not be sent to api.openai.com (or any other
        // endpoint) just because the process has GROQ_API_KEY exported.
        let mut openai = AppSettings {
            provider: "openai".to_string(),
            ..Default::default()
        };
        apply_groq_env_key(&mut openai, Some("gsk_envvalue".to_string()));
        assert!(openai.api_key.is_empty());

        let mut groq = AppSettings {
            provider: "groq".to_string(),
            ..Default::default()
        };
        apply_groq_env_key(&mut groq, Some("  gsk_envvalue  ".to_string()));
        assert_eq!(groq.api_key, "gsk_envvalue");

        // A stored key always wins over the environment.
        let mut stored = AppSettings {
            provider: "groq".to_string(),
            api_key: "gsk_stored".to_string(),
            ..Default::default()
        };
        apply_groq_env_key(&mut stored, Some("gsk_envvalue".to_string()));
        assert_eq!(stored.api_key, "gsk_stored");
    }

    /// Build a stored settings snapshot with per-provider keys.
    fn stored_settings(provider: &str, api_key: &str, extra: &[(&str, &str)]) -> AppSettings {
        let mut providers = HashMap::new();
        providers.insert(
            provider.to_lowercase(),
            ProviderConfig {
                api_key: api_key.to_string(),
                ..Default::default()
            },
        );
        for (name, key) in extra {
            providers.insert(
                name.to_lowercase(),
                ProviderConfig {
                    api_key: key.to_string(),
                    ..Default::default()
                },
            );
        }
        AppSettings {
            provider: provider.to_string(),
            api_key: api_key.to_string(),
            providers,
            ..Default::default()
        }
    }

    #[test]
    fn provider_switch_never_inherits_previous_provider_key() {
        // Stored: Groq active with a Groq credential.
        let existing = stored_settings("groq", "gsk_groq", &[]);
        // The UI switches to a provider that has no stored key. The masked
        // DTO sends empty keys everywhere.
        let merged = AppSettings {
            provider: "anthropic".to_string(),
            api_key: String::new(),
            providers: HashMap::from([
                (
                    "groq".to_string(),
                    ProviderConfig {
                        api_key: "gsk_groq".to_string(),
                        ..Default::default()
                    },
                ),
                (
                    "anthropic".to_string(),
                    ProviderConfig::default(),
                ),
            ]),
            ..Default::default()
        };
        let resolved = resolve_active_api_key(&merged, &existing);
        assert!(
            resolved.is_empty(),
            "the Groq credential must not follow a provider switch (got {resolved:?})"
        );
    }

    #[test]
    fn provider_switch_adopts_only_the_new_providers_own_key() {
        let existing = stored_settings("groq", "gsk_groq", &[("anthropic", "sk-ant")]);
        let merged = AppSettings {
            provider: "anthropic".to_string(),
            api_key: String::new(),
            providers: HashMap::from([(
                "anthropic".to_string(),
                ProviderConfig {
                    api_key: "sk-ant".to_string(),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        assert_eq!(resolve_active_api_key(&merged, &existing), "sk-ant");
    }

    #[test]
    fn same_provider_keeps_stored_key_and_pasted_key_wins() {
        let existing = stored_settings("groq", "gsk_groq", &[]);
        let masked = AppSettings {
            provider: "groq".to_string(),
            api_key: String::new(),
            ..Default::default()
        };
        assert_eq!(resolve_active_api_key(&masked, &existing), "gsk_groq");

        let pasted = AppSettings {
            provider: "groq".to_string(),
            api_key: "gsk_pasted".to_string(),
            ..Default::default()
        };
        assert_eq!(resolve_active_api_key(&pasted, &existing), "gsk_pasted");
    }
}
