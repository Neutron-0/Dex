//! Settings IPC Commands

use crate::engine::llm::LlmClient;
use crate::state::settings::{load_settings, save_settings, AppSettings};

#[tauri::command]
pub fn get_app_settings() -> Result<AppSettings, String> {
    // Masked DTO: real keys never leave the backend. The frontend renders
    // has_api_key and only sends a key when the user pastes a new one;
    // save_settings preserves the stored key on empty.
    let mut settings = load_settings();
    settings.has_api_key = !settings.api_key.trim().is_empty();
    settings.api_key = String::new();
    for cfg in settings.providers.values_mut() {
        cfg.has_api_key = !cfg.api_key.trim().is_empty();
        cfg.api_key = String::new();
    }
    Ok(settings)
}

#[tauri::command]
pub async fn save_app_settings(
    settings: AppSettings,
    voice: tauri::State<'_, crate::commands::voice::VoicePipelineHandle>,
) -> Result<(), String> {
    save_settings(&settings)?;
    // Refresh the voice pipeline's Laya engine so endpoint/enabled/threshold
    // changes apply immediately (previously only picked up at restart).
    let engine = std::sync::Arc::new(crate::engine::LayaEngine::new(
        &settings.laya_endpoint,
        settings.laya_enabled,
        settings.laya_confidence_threshold,
    ));
    let mut pipeline = voice.0.lock().await;
    pipeline.set_laya_engine(engine);
    Ok(())
}

#[tauri::command]
pub async fn test_llm_connection(settings: Option<AppSettings>) -> Result<String, String> {
    let mut s = settings.unwrap_or_else(load_settings);
    // Masked DTO: empty key means "use the stored key for this provider".
    if s.api_key.trim().is_empty() {
        let stored = load_settings();
        if stored.provider.to_lowercase() == s.provider.to_lowercase() && !stored.api_key.trim().is_empty() {
            s.api_key = stored.api_key.clone();
        } else if let Some(cfg) = stored.providers.get(&s.provider.to_lowercase()) {
            if !cfg.api_key.trim().is_empty() {
                s.api_key = cfg.api_key.clone();
            }
        }
    }
    let client = LlmClient::new(s.provider, s.model, s.api_key, s.base_url);
    client.test_connection().await
}

#[tauri::command]
pub async fn test_laya_connection(endpoint: Option<String>) -> Result<String, String> {
    let ep = endpoint.unwrap_or_else(|| load_settings().laya_endpoint);
    let engine = crate::engine::LayaEngine::new(&ep, true, 0.80);

    match engine.ping().await {
        Ok(Some(ms)) => Ok(format!("Laya Decision Engine operational at {} ({:.1}ms)", ep, ms)),
        Ok(None) => Ok(format!("Laya Decision Engine operational at {}", ep)),
        Err(err) => Err(err),
    }
}

#[tauri::command]
pub async fn evaluate_laya_decision(
    transcript: String,
    endpoint: Option<String>,
) -> Result<serde_json::Value, String> {
    let ep = endpoint.unwrap_or_else(|| load_settings().laya_endpoint);
    let engine = crate::engine::LayaEngine::new(&ep, true, 0.80);
    
    if let Some((intent, conf, source)) = engine.classify_voice_intent_with_source(&transcript).await {
        Ok(serde_json::json!({
            "intent": intent,
            "confidence": conf,
            "is_confident": conf >= 0.80,
            "source": source
        }))
    } else {
        Ok(serde_json::json!({
            "intent": "complex_react_plan",
            "confidence": 0.50,
            "is_confident": false,
            "source": "fallback_llm_planner"
        }))
    }
}
