//! Tauri IPC Command Handlers for Personalization & App-Style Mappings

use crate::personalization::{PersonalizationManager, PersonalizationProfile};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_personalization_profile(
    manager: State<'_, Arc<PersonalizationManager>>,
) -> Result<PersonalizationProfile, String> {
    Ok(manager.get_profile())
}

#[tauri::command]
pub async fn update_personalization_profile(
    profile: PersonalizationProfile,
    manager: State<'_, Arc<PersonalizationManager>>,
) -> Result<(), String> {
    manager.update_profile(profile)
}

#[tauri::command]
pub async fn set_app_style_mapping(
    process_name: String,
    dev_case_mode: String,
    manager: State<'_, Arc<PersonalizationManager>>,
) -> Result<(), String> {
    manager.set_mapping(process_name, dev_case_mode)
}
