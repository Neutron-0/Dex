//! Settings IPC Commands

use crate::engine::llm::LlmClient;
use crate::state::settings::{load_settings, save_settings, AppSettings};

#[tauri::command]
pub fn get_app_settings() -> Result<AppSettings, String> {
    Ok(load_settings())
}

#[tauri::command]
pub fn save_app_settings(settings: AppSettings) -> Result<(), String> {
    save_settings(&settings)
}

#[tauri::command]
pub async fn test_llm_connection(settings: Option<AppSettings>) -> Result<String, String> {
    let s = settings.unwrap_or_else(load_settings);
    let client = LlmClient::new(s.provider, s.model, s.api_key, s.base_url);
    client.test_connection().await
}

#[tauri::command]
pub async fn test_laya_connection(endpoint: Option<String>) -> Result<String, String> {
    let ep = endpoint.unwrap_or_else(|| load_settings().laya_endpoint);
    let engine = crate::engine::LayaEngine::new(&ep, true, 0.80);
    
    let mut state = std::collections::HashMap::new();
    state.insert("text".to_string(), "ping test".to_string());
    
    let mut questions = std::collections::HashMap::new();
    questions.insert(
        "is_alive".to_string(),
        crate::engine::LayaQuestion::Noul {
            instructions: "Is this engine online?".to_string(),
        },
    );
    
    let res = engine.decide(state, questions).await;
    if res.contains_key("is_alive") {
        Ok(format!("Laya Decision Engine operational at {}", ep))
    } else {
        Err(format!("Could not establish decision pipeline at {}", ep))
    }
}

#[tauri::command]
pub async fn evaluate_laya_decision(
    transcript: String,
    endpoint: Option<String>,
) -> Result<serde_json::Value, String> {
    let ep = endpoint.unwrap_or_else(|| load_settings().laya_endpoint);
    let engine = crate::engine::LayaEngine::new(&ep, true, 0.80);
    
    if let Some((intent, conf)) = engine.classify_voice_intent(&transcript).await {
        Ok(serde_json::json!({
            "intent": intent,
            "confidence": conf,
            "is_confident": conf >= 0.80,
            "source": "laya_system_1"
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
