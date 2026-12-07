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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub context_length: Option<u64>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModelTestResult {
    pub success: bool,
    pub latency_ms: u64,
    pub message: String,
}

#[tauri::command]
pub async fn fetch_available_models(
    provider: String,
    api_key: String,
    base_url: String,
) -> Result<Vec<ModelInfo>, String> {
    let p = provider.to_lowercase();
    let raw_base_url = if !base_url.trim().is_empty() {
        base_url.trim().to_string()
    } else {
        match p.as_str() {
            "openrouter" => "https://openrouter.ai/api/v1".to_string(),
            "nvidia" => "https://integrate.api.nvidia.com/v1".to_string(),
            "groq" => "https://api.groq.com/openai/v1".to_string(),
            "grok" | "xai" => "https://api.x.ai/v1".to_string(),
            "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai".to_string(),
            "deepseek" => "https://api.deepseek.com/v1".to_string(),
            "ollama" => "http://localhost:11434/v1".to_string(),
            "anthropic" => "https://api.anthropic.com/v1".to_string(),
            _ => "https://api.openai.com/v1".to_string(),
        }
    };
    let effective_base_url = crate::engine::llm::LlmClient::clean_base_url(&raw_base_url);

    if p == "anthropic" {
        return Ok(vec![
            ModelInfo {
                id: "claude-3-5-sonnet-20241022".to_string(),
                name: "Claude 3.5 Sonnet (Latest)".to_string(),
                context_length: Some(200000),
                description: Some("Anthropic state of the art reasoning & coding model".to_string()),
            },
            ModelInfo {
                id: "claude-3-5-haiku-20241022".to_string(),
                name: "Claude 3.5 Haiku".to_string(),
                context_length: Some(200000),
                description: Some("Fast, lightweight Anthropic model".to_string()),
            },
            ModelInfo {
                id: "claude-3-opus-20240229".to_string(),
                name: "Claude 3 Opus".to_string(),
                context_length: Some(200000),
                description: Some("Deepest reasoning model".to_string()),
            },
        ]);
    }

    let url = format!("{effective_base_url}/models");
    crate::privacy::PrivacyGate::shared()
        .validate_egress("", &url)
        .map_err(|e| format!("Privacy policy blocked model discovery request: {e}"))?;

    let client = crate::utils::shared_http_client();

    let mut req = client.get(&url);
    if !api_key.trim().is_empty() {
        req = req.header("Authorization", format!("Bearer {}", api_key.trim()));
    }
    if p == "openrouter" || effective_base_url.contains("openrouter.ai") {
        req = req.header("HTTP-Referer", "https://dex.local")
                 .header("X-Title", "Dex");
    }

    let resp = req.send().await.map_err(|e| format!("Failed to query models from {url}: {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Provider returned HTTP {status}: {body}"));
    }

fn is_supported_chat_model(raw_id: &str) -> bool {
    let lower = raw_id.to_lowercase();
    // Exclude deprecated placeholders
    if lower == "compound-mini" || lower == "groq/compound-mini" || lower == "openrouter/auto" || lower == "auto" {
        return false;
    }
    // Exclude speech-to-text, TTS, audio-only
    if lower.contains("whisper") || lower.contains("tts-") || lower.contains("canary") {
        return false;
    }
    // Exclude embeddings
    if lower.contains("embedding") || lower.contains("embed") || lower.contains("bge-") {
        return false;
    }
    // Exclude image generation
    if lower.contains("dall-e") || lower.contains("imagen") || lower.contains("midjourney") {
        return false;
    }
    // Exclude moderation / guardrails / rerank
    if lower.contains("moderation") || lower.contains("guard") || lower.contains("rerank") {
        return false;
    }
    // Exclude legacy completion-only base models that fail on /chat/completions
    if lower.contains("davinci") || lower.contains("babbage") || lower.contains("curie") || lower.contains("ada") {
        return false;
    }
    true
}

    let val: serde_json::Value = resp.json().await.map_err(|e| format!("Failed to parse models JSON: {e}"))?;
    let mut list = Vec::new();

    if let Some(data) = val.get("data").and_then(|d| d.as_array()) {
        for item in data {
            if let Some(raw_id) = item.get("id").and_then(|i| i.as_str()) {
                if !is_supported_chat_model(raw_id) {
                    continue;
                }
                let id = crate::engine::llm::LlmClient::clean_model_name_for_provider(&p, &effective_base_url, raw_id);
                if !is_supported_chat_model(&id) {
                    continue;
                }
                let name = item.get("name").and_then(|n| n.as_str()).unwrap_or(&id).to_string();
                let context_length = item.get("context_length").and_then(|c| c.as_u64());
                let description = item.get("description").and_then(|d| d.as_str()).map(|s| s.to_string());
                list.push(ModelInfo {
                    id,
                    name,
                    context_length,
                    description,
                });
            }
        }
    } else if let Some(models) = val.get("models").and_then(|m| m.as_array()) {
        for item in models {
            let raw_name = item.get("name").and_then(|n| n.as_str()).unwrap_or("unknown");
            if !is_supported_chat_model(raw_name) {
                continue;
            }
            let id = crate::engine::llm::LlmClient::clean_model_name_for_provider(&p, &effective_base_url, raw_name);
            if !is_supported_chat_model(&id) {
                continue;
            }
            list.push(ModelInfo {
                id: id.clone(),
                name: id,
                context_length: None,
                description: None,
            });
        }
    }

    list.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(list)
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
        if let Some(cfg) = app_settings.providers.get(&provider.to_lowercase()) {
            if effective_key.trim().is_empty() && !cfg.api_key.trim().is_empty() {
                effective_key = cfg.api_key.clone();
            }
            if effective_url.trim().is_empty() && !cfg.base_url.trim().is_empty() {
                effective_url = cfg.base_url.clone();
            }
        }
    }

    let client = crate::engine::llm::LlmClient::new(
        provider.clone(),
        model.clone(),
        effective_key,
        effective_url,
    );

    let resolved_model = client.resolve_model();
    let start = std::time::Instant::now();
    let prompt = "Respond with 'pong' and nothing else.";
    match client.complete_chat("You are a connection test.", prompt).await {
        Ok(reply) => {
            let latency_ms = start.elapsed().as_millis() as u64;
            Ok(ModelTestResult {
                success: true,
                latency_ms,
                message: format!("Verified model '{}' successfully ({}ms): {}", resolved_model, latency_ms, reply.trim()),
            })
        }
        Err(err) => {
            Ok(ModelTestResult {
                success: false,
                latency_ms: 0,
                message: err,
            })
        }
    }
}
