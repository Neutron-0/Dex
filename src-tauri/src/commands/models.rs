//! Tauri IPC Command Handlers for Local Model Management

use crate::models::{ModelDownloadProgress, ModelManager, ModelSpec};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn list_models(
    manager: State<'_, Arc<ModelManager>>,
) -> Result<Vec<ModelSpec>, String> {
    Ok(manager.list_models())
}

#[tauri::command]
pub async fn get_model_status(
    model_id: String,
    manager: State<'_, Arc<ModelManager>>,
) -> Result<ModelSpec, String> {
    manager
        .get_model(&model_id)
        .ok_or_else(|| format!("Model '{model_id}' not found"))
}

#[tauri::command]
pub async fn set_active_model(
    model_id: String,
    manager: State<'_, Arc<ModelManager>>,
) -> Result<(), String> {
    manager.set_active_model(&model_id)
}

#[tauri::command]
pub async fn warmup_model(
    model_id: String,
    manager: State<'_, Arc<ModelManager>>,
) -> Result<String, String> {
    manager.warmup_model(&model_id)
}

#[tauri::command]
pub async fn download_model(
    model_id: String,
    app_handle: AppHandle,
    manager: State<'_, Arc<ModelManager>>,
) -> Result<(), String> {
    let handle = app_handle.clone();
    let callback = move |prog: ModelDownloadProgress| {
        let _ = handle.emit("models:download_progress", &prog);
    };

    manager.start_download(model_id, callback).await
}

#[tauri::command]
pub async fn cancel_model_download(
    model_id: String,
    manager: State<'_, Arc<ModelManager>>,
) -> Result<(), String> {
    manager.cancel_download(&model_id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapability {
    Chat,
    Reasoning,
    ToolCalling,
    SpeechToText,
    TextToSpeech,
    Vision,
    Embedding,
}

impl ModelCapability {
    pub fn from_provider_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "chat" | "text" | "completion" | "completions" | "chat/completions" | "text-generation" => Some(Self::Chat),
            "reasoning" | "thinking" => Some(Self::Reasoning),
            "tool_calling" | "tool-calling" | "function_calling" | "tools" => Some(Self::ToolCalling),
            "speech_to_text" | "speech-to-text" | "stt" | "asr" | "transcription" | "audio/transcriptions" => Some(Self::SpeechToText),
            "text_to_speech" | "text-to-speech" | "tts" | "audio/speech" => Some(Self::TextToSpeech),
            "vision" | "multimodal" | "image" | "image_url" => Some(Self::Vision),
            "embedding" | "embeddings" => Some(Self::Embedding),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Reasoning => "reasoning",
            Self::ToolCalling => "tool_calling",
            Self::SpeechToText => "speech_to_text",
            Self::TextToSpeech => "text_to_speech",
            Self::Vision => "vision",
            Self::Embedding => "embedding",
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub context_length: Option<u64>,
    pub description: Option<String>,
    /// Capabilities established from provider metadata. Empty means "unknown" —
    /// the model is still listed; Dex never invents capabilities for it.
    #[serde(default)]
    pub capabilities: Vec<ModelCapability>,
    #[serde(default)]
    pub owned_by: Option<String>,
    #[serde(default)]
    pub created: Option<i64>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModelTestResult {
    pub success: bool,
    pub latency_ms: u64,
    pub message: String,
}

/// Typed outcome of an authenticated model-discovery request. A non-empty API
/// key field alone never counts as "connected" — only a successful
/// authenticated response from the provider's model endpoint does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderValidationStatus {
    NotConfigured,
    Authenticated,
    InvalidKey,
    PermissionDenied,
    RateLimited,
    NetworkUnavailable,
    ProviderUnavailable,
    PrivacyBlocked,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProviderValidationResult {
    pub status: ProviderValidationStatus,
    pub message: String,
    pub latency_ms: u64,
    pub http_status: Option<u16>,
    pub models: Vec<ModelInfo>,
    pub provider: String,
    pub base_url: String,
}

pub fn resolve_provider_base_url(provider: &str, base_url: &str) -> String {
    let raw = if !base_url.trim().is_empty() {
        base_url.trim().to_string()
    } else {
        match provider.to_lowercase().as_str() {
            "openrouter" => "https://openrouter.ai/api/v1".to_string(),
            "nvidia" => "https://integrate.api.nvidia.com/v1".to_string(),
            "groq" => "https://api.groq.com/openai/v1".to_string(),
            "grok" | "xai" => "https://api.x.ai/v1".to_string(),
            "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai".to_string(),
            "deepseek" => "https://api.deepseek.com/v1".to_string(),
            "ollama" => "http://localhost:11434/v1".to_string(),
            "anthropic" => "https://api.anthropic.com/v1".to_string(),
            // A custom provider without an explicit endpoint must not fall
            // back to a cloud default — the pasted key would be sent to
            // api.openai.com, a provider the user never selected.
            "custom" | "local" => String::new(),
            _ => "https://api.openai.com/v1".to_string(),
        }
    };
    crate::engine::llm::LlmClient::clean_base_url(&raw)
}

/// Remove any accidental occurrence of the credential from diagnostic text and
/// bound its size. Provider error bodies must never echo secrets into the UI.
pub fn scrub_secret(text: &str, secret: &str) -> String {
    let mut out = text.to_string();
    let trimmed = secret.trim();
    if !trimmed.is_empty() {
        out = out.replace(trimmed, "***");
    }
    if out.chars().count() > 400 {
        out = out.chars().take(400).collect::<String>() + "…";
    }
    out
}

/// Verified capability metadata for Groq-hosted models, keyed by exact model
/// ID. Source: Groq model documentation (console.groq.com/docs/models),
/// retrieved as provider metadata — not pattern matching on names. IDs not in
/// this table (and providers without capability fields in their response)
/// stay "unknown" instead of being guessed.
fn verified_groq_capabilities(id: &str) -> Vec<ModelCapability> {
    use ModelCapability::*;
    match id {
        "llama-3.3-70b-versatile" => vec![Chat, ToolCalling],
        "llama-3.1-8b-instant" => vec![Chat, ToolCalling],
        "gemma2-9b-it" => vec![Chat],
        "qwen-qwq-32b" => vec![Chat, Reasoning],
        "deepseek-r1-distill-llama-70b" => vec![Chat, Reasoning],
        "llama-3.2-11b-vision-preview" => vec![Chat, Vision],
        "llama-3.2-90b-vision-preview" => vec![Chat, Vision],
        "meta-llama/llama-4-scout-17b-16e-instruct" => vec![Chat, Vision, ToolCalling],
        "meta-llama/llama-4-maverick-17b-128e-instruct" => vec![Chat, Vision, ToolCalling],
        "whisper-large-v3" => vec![SpeechToText],
        "whisper-large-v3-turbo" => vec![SpeechToText],
        "distil-whisper-large-v3-en" => vec![SpeechToText],
        "canary-1b-asr" => vec![SpeechToText],
        "canary-1b-flash" => vec![SpeechToText],
        "playai-tts" => vec![TextToSpeech],
        "playai-tts-arabic" => vec![TextToSpeech],
        "orpheus-v1-english" => vec![TextToSpeech],
        "orpheus-arabic-saudi" => vec![TextToSpeech],
        // IDs confirmed in the live Groq catalogue for this account class
        // (2026-12-09): chat/reasoning models that replaced llama-3.3-70b.
        "qwen/qwen3.8-27b" => vec![Chat, Reasoning],
        "openai/gpt-oss-120b" => vec![Chat, Reasoning],
        "openai/gpt-oss-20b" => vec![Chat],
        "allam-2-7b" => vec![Chat],
        "canopylabs/orpheus-v1-english" => vec![TextToSpeech],
        "canopylabs/orpheus-arabic-saudi" => vec![TextToSpeech],
        _ => vec![],
    }
}

/// Establish capabilities for one raw catalogue entry from provider metadata
/// first (explicit capability lists, supported endpoints, modality), then the
/// verified Groq metadata table. Never from name patterns alone.
pub fn capabilities_for_entry(provider: &str, base_url: &str, id: &str, item: &serde_json::Value) -> Vec<ModelCapability> {
    let mut caps: Vec<ModelCapability> = Vec::new();
    let push = |c: ModelCapability, caps: &mut Vec<ModelCapability>| {
        if !caps.contains(&c) {
            caps.push(c);
        }
    };

    if let Some(arr) = item.get("capabilities").and_then(|v| v.as_array()) {
        for c in arr.iter().filter_map(|v| v.as_str()) {
            if let Some(cap) = ModelCapability::from_provider_str(c) {
                push(cap, &mut caps);
            }
        }
    }
    if let Some(arr) = item.get("supported_endpoints").and_then(|v| v.as_array()) {
        for e in arr.iter().filter_map(|v| v.as_str()) {
            let lower = e.to_lowercase();
            if lower.contains("chat/completions") {
                push(ModelCapability::Chat, &mut caps);
            } else if lower.contains("audio/transcriptions") {
                push(ModelCapability::SpeechToText, &mut caps);
            } else if lower.contains("audio/speech") {
                push(ModelCapability::TextToSpeech, &mut caps);
            } else if lower.contains("embeddings") {
                push(ModelCapability::Embedding, &mut caps);
            }
        }
    }
    if let Some(modality) = item
        .get("architecture")
        .and_then(|a| a.get("modality"))
        .and_then(|m| m.as_str())
    {
        let lower = modality.to_lowercase();
        if lower.contains("text") {
            push(ModelCapability::Chat, &mut caps);
        }
        if lower.contains("image") || lower.contains("video") || lower.contains("audio") {
            push(ModelCapability::Vision, &mut caps);
        }
    }

    if caps.is_empty() && (provider.eq_ignore_ascii_case("groq") || base_url.contains("groq.com")) {
        caps = verified_groq_capabilities(id);
    }
    caps
}

/// Parse a provider model-catalogue payload (`{data:[…]}` OpenAI-style,
/// `{models:[…]}` Gemini-style, or Anthropic `{data:[{id,display_name}]}`).
/// Every returned model is preserved — including speech-to-text, TTS and
/// embedding models — with capabilities attached where known.
pub fn parse_models_response(provider: &str, base_url: &str, val: &serde_json::Value) -> Vec<ModelInfo> {
    let mut list = Vec::new();

    if let Some(data) = val.get("data").and_then(|d| d.as_array()) {
        for item in data {
            let Some(raw_id) = item.get("id").and_then(|i| i.as_str()) else { continue; };
            let id = crate::engine::llm::LlmClient::clean_model_name_for_provider(provider, base_url, raw_id);
            let name = item
                .get("name")
                .or_else(|| item.get("display_name"))
                .and_then(|n| n.as_str())
                .unwrap_or(&id)
                .to_string();
            let context_length = item
                .get("context_length")
                .or_else(|| item.get("context_window"))
                .or_else(|| item.get("max_context_length"))
                .and_then(|c| c.as_u64());
            let description = item.get("description").and_then(|d| d.as_str()).map(|s| s.to_string());
            let owned_by = item.get("owned_by").and_then(|o| o.as_str()).map(|s| s.to_string());
            let created = item.get("created").and_then(|c| c.as_i64());
            let capabilities = capabilities_for_entry(provider, base_url, &id, item);
            list.push(ModelInfo { id, name, context_length, description, capabilities, owned_by, created });
        }
    } else if let Some(models) = val.get("models").and_then(|m| m.as_array()) {
        for item in models {
            let raw_name = item.get("name").and_then(|n| n.as_str()).unwrap_or("unknown");
            let id = crate::engine::llm::LlmClient::clean_model_name_for_provider(provider, base_url, raw_name);
            let capabilities = capabilities_for_entry(provider, base_url, &id, item);
            list.push(ModelInfo {
                name: id.clone(),
                id,
                context_length: None,
                description: None,
                capabilities,
                owned_by: None,
                created: None,
            });
        }
    }

    list.sort_by(|a, b| a.id.cmp(&b.id));
    list.dedup_by(|a, b| a.id == b.id);
    list
}

#[tauri::command]
pub async fn validate_provider(
    provider: String,
    api_key: String,
    base_url: String,
) -> ProviderValidationResult {
    let p = provider.to_lowercase();
    // Empty key = use the stored key for this provider (the settings DTO
    // masks keys, so the UI legitimately sends empty for a saved key).
    let key = if api_key.trim().is_empty() {
        let stored = crate::state::settings::load_settings();
        if stored.provider.to_lowercase() == p {
            stored.api_key.clone()
        } else {
            stored
                .providers
                .get(&p)
                .map(|c| c.api_key.clone())
                .unwrap_or_default()
        }
    } else {
        api_key.trim().to_string()
    };
    // A Groq key (`gsk_…`) pasted while the xAI/Grok provider is selected
    // would otherwise be sent to api.x.ai and always rejected. Route it to
    // the Groq endpoint and say so in the result message. Host comparison
    // is exact: `groq.com.evil.example` must not count as Groq.
    let base_host = base_url
        .split("://")
        .nth(1)
        .unwrap_or(&base_url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let groq_key_under_xai = (p == "grok" || p == "xai")
        && key.starts_with("gsk_")
        && base_host != "groq.com"
        && base_host != "api.groq.com";
    let effective_base_url = if groq_key_under_xai {
        "https://api.groq.com/openai/v1".to_string()
    } else {
        resolve_provider_base_url(&p, &base_url)
    };
    let start = std::time::Instant::now();
    let elapsed = || start.elapsed().as_millis() as u64;

    let base_result = |status, message: String, http_status, models| ProviderValidationResult {
        status,
        message: if groq_key_under_xai {
            format!("Detected a Groq API key (gsk_…) while the xAI/Grok provider was selected, so it was validated against Groq. Switch the provider to Groq. {message}")
        } else {
            message
        },
        latency_ms: elapsed(),
        http_status,
        models,
        provider: p.clone(),
        base_url: effective_base_url.clone(),
    };

    if p != "ollama" && key.is_empty() {
        return base_result(
            ProviderValidationStatus::NotConfigured,
            "No API key configured. Paste a key, then validate to discover available models.".to_string(),
            None,
            vec![],
        );
    }

    if effective_base_url.trim().is_empty() {
        // No endpoint to talk to (custom provider without a base URL).
        // Never substitute a cloud default here.
        return base_result(
            ProviderValidationStatus::NotConfigured,
            "No endpoint configured for this provider. Enter a base URL (for example http://localhost:1234/v1) before validating.".to_string(),
            None,
            vec![],
        );
    }

    let url = format!("{effective_base_url}/models");
    if let Err(e) = crate::privacy::PrivacyGate::shared().validate_egress("", &url) {
        return base_result(
            ProviderValidationStatus::PrivacyBlocked,
            format!("Privacy policy blocked model discovery request: {e}"),
            None,
            vec![],
        );
    }

    let client = crate::utils::shared_http_client();
    let mut req = client.get(&url);
    if p == "anthropic" {
        req = req.header("x-api-key", &key).header("anthropic-version", "2023-06-01");
    } else if !key.is_empty() {
        req = req.header("Authorization", format!("Bearer {key}"));
    }
    if p == "openrouter" || effective_base_url.contains("openrouter.ai") {
        req = req.header("HTTP-Referer", "https://dex.local").header("X-Title", "Dex");
    }

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            let msg = if e.is_connect() || e.is_timeout() {
                format!("Provider unreachable at {effective_base_url}: {e}")
            } else {
                format!("Model discovery request to {url} failed: {e}")
            };
            return base_result(
                ProviderValidationStatus::NetworkUnavailable,
                scrub_secret(&msg, &key),
                None,
                vec![],
            );
        }
    };

    let status_code = resp.status();
    if !status_code.is_success() {
        // Bounded read: an error body must not buffer unbounded (and the
        // message only ever shows a short excerpt).
        let body_bytes = crate::native::web::read_bytes_capped(resp, 64 * 1024)
            .await
            .unwrap_or_default();
        let body_full = String::from_utf8_lossy(&body_bytes).into_owned();
        let body: String = crate::utils::truncate_str(body_full.trim(), 500).to_string();
        let (status, label) = match status_code.as_u16() {
            401 => (ProviderValidationStatus::InvalidKey, "API key rejected (HTTP 401)"),
            403 => (ProviderValidationStatus::PermissionDenied, "Permission denied (HTTP 403)"),
            429 => (ProviderValidationStatus::RateLimited, "Rate limited by provider (HTTP 429)"),
            code if code >= 500 => (ProviderValidationStatus::ProviderUnavailable, "Provider unavailable (HTTP 5xx)"),
            _ => (ProviderValidationStatus::ProviderUnavailable, "Provider returned an error"),
        };
        return base_result(
            status,
            scrub_secret(&format!("{label}: {}", body.trim()), &key),
            Some(status_code.as_u16()),
            vec![],
        );
    }

    // Bounded read (2 MiB): `resp.json()` would happily buffer an
    // unbounded catalog/error payload into memory.
    let val: serde_json::Value =
        match crate::native::web::read_bytes_capped(resp, 2 * 1024 * 1024).await {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(v) => v,
                Err(e) => {
                    return base_result(
                        ProviderValidationStatus::ProviderUnavailable,
                        format!("Provider responded but the model list could not be parsed: {e}"),
                        Some(status_code.as_u16()),
                        vec![],
                    )
                }
            },
            Err(e) => {
                return base_result(
                    ProviderValidationStatus::ProviderUnavailable,
                    format!("Provider responded but the model list could not be read: {e}"),
                    Some(status_code.as_u16()),
                    vec![],
                )
            }
        };

    let models = parse_models_response(&p, &effective_base_url, &val);
    if models.is_empty() {
        return base_result(
            ProviderValidationStatus::ProviderUnavailable,
            "Authenticated, but the provider returned no models.".to_string(),
            Some(status_code.as_u16()),
            vec![],
        );
    }

    base_result(
        ProviderValidationStatus::Authenticated,
        format!("Authenticated. {} model(s) discovered from the provider catalogue.", models.len()),
        Some(status_code.as_u16()),
        models,
    )
}

#[tauri::command]
pub async fn fetch_available_models(
    provider: String,
    api_key: String,
    base_url: String,
) -> Result<Vec<ModelInfo>, String> {
    let result = validate_provider(provider, api_key, base_url).await;
    if result.status == ProviderValidationStatus::Authenticated {
        Ok(result.models)
    } else {
        Err(result.message)
    }
}

#[tauri::command]
pub async fn test_model_connection(
    provider: String,
    model: String,
    api_key: String,
    base_url: String,
) -> Result<ModelTestResult, String> {
    let mut effective_key = api_key;
    let mut effective_url = base_url;
    if effective_key.trim().is_empty() || effective_url.trim().is_empty() {
        let app_settings = crate::state::settings::load_settings();
        // Masked-DTO era: empty key means "use the stored key" — check the
        // top-level active key as well as the per-provider snapshot.
        if effective_key.trim().is_empty()
            && app_settings.provider.to_lowercase() == provider.to_lowercase()
            && !app_settings.api_key.trim().is_empty()
        {
            effective_key = app_settings.api_key.clone();
        }
        if let Some(cfg) = app_settings.providers.get(&provider.to_lowercase()) {
            if effective_key.trim().is_empty() && !cfg.api_key.trim().is_empty() {
                effective_key = cfg.api_key.clone();
            }
            if effective_url.trim().is_empty() && !cfg.base_url.trim().is_empty() {
                effective_url = cfg.base_url.clone();
            }
        }
    }

    let model = model.trim().to_string();
    if model.is_empty() {
        return Ok(ModelTestResult {
            success: false,
            latency_ms: 0,
            message: "No model selected. Discover models from the provider catalogue and assign one to the Primary assistant role first.".to_string(),
        });
    }

    let client = crate::engine::llm::LlmClient::new(
        provider.clone(),
        model.clone(),
        effective_key.clone(),
        effective_url,
    );

    let start = std::time::Instant::now();
    let messages = vec![
        serde_json::json!({ "role": "system", "content": "You are a connection test." }),
        serde_json::json!({ "role": "user", "content": "Respond with 'pong' and nothing else." }),
    ];
    // Deliberately uses the exact user-selected model: no silent substitution.
    match client.complete_messages_with_model(&messages, &model).await {
        Ok(reply) => {
            let latency_ms = start.elapsed().as_millis() as u64;
            Ok(ModelTestResult {
                success: true,
                latency_ms,
                message: format!("Verified model '{}' successfully ({}ms): {}", model, latency_ms, reply.trim()),
            })
        }
        Err(err) => Ok(ModelTestResult {
            success: false,
            latency_ms: 0,
            message: scrub_secret(&err, &effective_key),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_preserves_non_chat_models_with_capabilities() {
        let payload = json!({
            "object": "list",
            "data": [
                {"id": "llama-3.3-70b-versatile", "object": "model", "created": 1700000000, "owned_by": "Meta"},
                {"id": "whisper-large-v3", "object": "model", "created": 1700000000, "owned_by": "OpenAI"},
                {"id": "some-future-model-2099", "object": "model"}
            ]
        });
        let models = parse_models_response("groq", "https://api.groq.com/openai/v1", &payload);
        assert_eq!(models.len(), 3, "all discovered models must be preserved, none filtered out");
        let chat = models.iter().find(|m| m.id == "llama-3.3-70b-versatile").unwrap();
        assert!(chat.capabilities.contains(&ModelCapability::Chat));
        let stt = models.iter().find(|m| m.id == "whisper-large-v3").unwrap();
        assert!(stt.capabilities.contains(&ModelCapability::SpeechToText));
        assert!(!stt.capabilities.contains(&ModelCapability::Chat), "Whisper must never be classified as a chat model");
        let unknown = models.iter().find(|m| m.id == "some-future-model-2099").unwrap();
        assert!(unknown.capabilities.is_empty(), "unknown models stay unknown instead of being guessed");
    }

    #[test]
    fn parse_uses_provider_endpoint_metadata() {
        let payload = json!({
            "data": [
                {"id": "vendor/audio-1", "supported_endpoints": ["https://api.example.com/v1/audio/transcriptions"]},
                {"id": "vendor/embed-1", "capabilities": ["embedding"]}
            ]
        });
        let models = parse_models_response("custom", "https://api.example.com/v1", &payload);
        let audio = models.iter().find(|m| m.id == "vendor/audio-1").unwrap();
        assert_eq!(audio.capabilities, vec![ModelCapability::SpeechToText]);
        let embed = models.iter().find(|m| m.id == "vendor/embed-1").unwrap();
        assert_eq!(embed.capabilities, vec![ModelCapability::Embedding]);
    }

    #[test]
    fn scrub_secret_redacts_key_and_bounds_length() {
        let out = scrub_secret("bad key sk-secret-123 rejected", "sk-secret-123");
        assert!(!out.contains("sk-secret-123"));
        let long = "x".repeat(1000);
        assert!(scrub_secret(&long, "").chars().count() <= 401);
    }

    #[test]
    fn groq_base_url_resolves_without_hardcoded_models() {
        assert_eq!(
            resolve_provider_base_url("groq", ""),
            "https://api.groq.com/openai/v1"
        );
        assert_eq!(
            resolve_provider_base_url("groq", "https://api.groq.com/openai/v1/models"),
            "https://api.groq.com/openai/v1"
        );
    }

    #[test]
    fn custom_provider_never_falls_back_to_a_cloud_endpoint() {
        // No base URL -> no endpoint. Falling back to api.openai.com would
        // send the user's pasted key and prompts to a provider they never
        // selected.
        assert_eq!(resolve_provider_base_url("custom", ""), "");
        assert_eq!(resolve_provider_base_url("custom", "   "), "");
        assert_eq!(resolve_provider_base_url("local", ""), "");
        // An explicit endpoint is still honoured.
        assert_eq!(
            resolve_provider_base_url("custom", "http://localhost:1234/v1"),
            "http://localhost:1234/v1"
        );
        // Known cloud providers keep their documented default.
        assert_eq!(
            resolve_provider_base_url("openai", ""),
            "https://api.openai.com/v1"
        );
    }

    #[tokio::test]
    async fn validating_a_custom_provider_without_endpoint_is_not_configured() {
        let result = validate_provider(
            "custom".to_string(),
            "sk-user-pasted-key".to_string(),
            String::new(),
        )
        .await;
        assert_eq!(result.status, ProviderValidationStatus::NotConfigured);
        assert!(
            result.message.to_lowercase().contains("base url"),
            "unexpected message: {}",
            result.message
        );
        assert!(result.models.is_empty());
    }
}
