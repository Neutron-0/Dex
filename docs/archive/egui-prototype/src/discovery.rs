//! Zero-config auto-discovery for local LLM / SLM engines (Ollama, LM Studio, vLLM).

use std::time::Duration;
use serde::Deserialize;

/// Detected local LLM instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalInstance {
    pub name: &'static str,
    pub base_url: &'static str,
    pub default_model: String,
    pub available_models: Vec<String>,
}

#[derive(Deserialize)]
struct OllamaTagsResponse {
    models: Vec<OllamaModelItem>,
}

#[derive(Deserialize)]
struct OllamaModelItem {
    name: String,
}

#[derive(Deserialize)]
struct OpenAiModelsResponse {
    data: Vec<OpenAiModelItem>,
}

#[derive(Deserialize)]
struct OpenAiModelItem {
    id: String,
}

/// Probe local Ollama instance (`http://127.0.0.1:11434`).
pub async fn probe_ollama() -> Option<LocalInstance> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(800))
        .build()
        .ok()?;

    let res = client
        .get("http://127.0.0.1:11434/api/tags")
        .send()
        .await
        .ok()?;

    if !res.status().is_success() {
        return None;
    }

    let body: OllamaTagsResponse = res.json().await.ok()?;
    let models: Vec<String> = body.models.into_iter().map(|m| m.name).collect();
    if models.is_empty() {
        return None;
    }

    let default_model = models[0].clone();
    Some(LocalInstance {
        name: "Ollama (Local)",
        base_url: "http://127.0.0.1:11434/v1",
        default_model,
        available_models: models,
    })
}

/// Probe local LM Studio instance (`http://127.0.0.1:1234`).
pub async fn probe_lm_studio() -> Option<LocalInstance> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(800))
        .build()
        .ok()?;

    let res = client
        .get("http://127.0.0.1:1234/v1/models")
        .send()
        .await
        .ok()?;

    if !res.status().is_success() {
        return None;
    }

    let body: OpenAiModelsResponse = res.json().await.ok()?;
    let models: Vec<String> = body.data.into_iter().map(|m| m.id).collect();
    if models.is_empty() {
        return None;
    }

    let default_model = models[0].clone();
    Some(LocalInstance {
        name: "LM Studio (Local)",
        base_url: "http://127.0.0.1:1234/v1",
        default_model,
        available_models: models,
    })
}

/// Probe all known local AI instances in parallel.
pub async fn probe_all_local() -> Vec<LocalInstance> {
    let (ollama, lm_studio) = tokio::join!(probe_ollama(), probe_lm_studio());
    let mut instances = Vec::new();
    if let Some(o) = ollama {
        instances.push(o);
    }
    if let Some(l) = lm_studio {
        instances.push(l);
    }
    instances
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_json_deserialization() {
        let json_data = r#"{"models":[{"name":"llama3.2:3b"},{"name":"qwen2.5-coder:7b"}]}"#;
        let parsed: OllamaTagsResponse = serde_json::from_str(json_data).unwrap();
        assert_eq!(parsed.models.len(), 2);
        assert_eq!(parsed.models[0].name, "llama3.2:3b");
    }

    #[test]
    fn openai_models_deserialization() {
        let json_data = r#"{"data":[{"id":"mistral-nemo-instruct-2407"},{"id":"hermes-3-llama-3.1-8b"}]}"#;
        let parsed: OpenAiModelsResponse = serde_json::from_str(json_data).unwrap();
        assert_eq!(parsed.data.len(), 2);
        assert_eq!(parsed.data[1].id, "hermes-3-llama-3.1-8b");
    }
}
