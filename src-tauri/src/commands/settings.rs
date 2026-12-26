//! Settings IPC Commands

use crate::engine::llm::LlmClient;
use crate::state::settings::{load_settings, save_settings, AppSettings};

#[tauri::command]
pub fn get_app_settings() -> Result<AppSettings, String> {
    // Masked DTO: secrets never leave the backend.
    let mut settings = load_settings();
    settings.has_telegram_token = !settings.telegram_bot_token.trim().is_empty();
    settings.telegram_bot_token = String::new();
    Ok(settings)
}

#[tauri::command]
pub async fn save_app_settings(settings: AppSettings) -> Result<(), String> {
    save_settings(&settings)
}

#[tauri::command]
pub async fn test_llm_connection(settings: Option<AppSettings>) -> Result<String, String> {
    let s = settings.unwrap_or_else(load_settings);
    let client = LlmClient::from_settings_obj(&s);
    client.test_connection().await
}
