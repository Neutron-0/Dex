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
