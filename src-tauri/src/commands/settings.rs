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
