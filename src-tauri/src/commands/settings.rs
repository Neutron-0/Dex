//! Settings IPC Commands

use crate::state::settings::{load_settings, save_settings, AppSettings};

#[tauri::command]
pub fn get_app_settings() -> Result<AppSettings, String> {
    Ok(load_settings())
}

#[tauri::command]
pub fn save_app_settings(settings: AppSettings) -> Result<(), String> {
    save_settings(&settings)
}
