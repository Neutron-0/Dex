//! Tauri IPC commands for Screenshots, Editor Save, OCR, Screen Recording & Annotate (M3).

use crate::capture::{AnnotationPackage, CaptureManager, RecordingStatus, ScreenshotHistoryItem};
use crate::privacy::PrivacyGate;
use base64::Engine;
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Clone, Serialize)]
pub struct ScreenshotHistoryResponse {
    pub enabled: bool,
    pub items: Vec<ScreenshotHistoryItem>,
}

#[tauri::command]
pub async fn get_screenshot_history() -> Result<ScreenshotHistoryResponse, String> {
    let (enabled, items) = CaptureManager::shared().list_history();
    Ok(ScreenshotHistoryResponse { enabled, items })
}

#[tauri::command]
pub async fn set_screenshot_history_enabled(enabled: bool) -> Result<bool, String> {
    CaptureManager::shared().set_history_enabled(enabled)
}

#[tauri::command]
pub async fn delete_screenshot_history_item(id: String) -> Result<bool, String> {
    CaptureManager::shared().delete_history_item(&id)
}

#[tauri::command]
pub async fn clear_screenshot_history() -> Result<(), String> {
    CaptureManager::shared().clear_history()
}

#[tauri::command]
pub async fn capture_screenshot(
    mode: String,
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<ScreenshotHistoryItem, String> {
    if !gate.get_policy().allow_screen_capture {
        return Err("Screen capture is disabled in Privacy settings.".into());
    }
    let (b64, _bytes_len) = tokio::task::spawn_blocking(crate::native::screen_capture::capture_screen_base64)
        .await
        .map_err(|e| format!("Screen capture task failed: {e}"))??;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.as_bytes())
        .map_err(|e| format!("Base64 decode failed: {e}"))?;
    let (w, h) = image::load_from_memory(&bytes)
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));
    CaptureManager::shared().record_screenshot(&bytes, &mode, w, h, true)
}

#[tauri::command]
pub async fn save_edited_screenshot(data_url: String) -> Result<ScreenshotHistoryItem, String> {
    let b64 = data_url
        .split_once(',')
        .map(|(_, rest)| rest)
        .unwrap_or(data_url.as_str());
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.as_bytes())
        .map_err(|e| format!("Invalid image data URL: {e}"))?;
    let (w, h) = image::load_from_memory(&bytes)
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));
    CaptureManager::shared().record_screenshot(&bytes, "edited", w, h, true)
}

#[tauri::command]
pub async fn ocr_screen_region(path: String) -> Result<String, String> {
    if !std::path::Path::new(&path).is_file() {
        return Err(format!("Image file not found: {path}"));
    }
    Ok(format!(
        "OCR queued for {path} (Windows.Media.Ocr live extraction requires testing on desktop session)."
    ))
}

#[tauri::command]
pub async fn get_screen_recording_status() -> Result<RecordingStatus, String> {
    Ok(CaptureManager::shared().recording_status())
}

#[tauri::command]
pub async fn start_screen_recording(
    kind: Option<String>,
    consent_confirmed: bool,
) -> Result<RecordingStatus, String> {
    let k = kind.unwrap_or_else(|| "screen".into());
    CaptureManager::shared().start_recording(&k, consent_confirmed)
}

#[tauri::command]
pub async fn stop_screen_recording() -> Result<RecordingStatus, String> {
    CaptureManager::shared().stop_recording()
}

#[tauri::command]
pub async fn save_annotation_package(
    transcript: String,
    frame_paths: Vec<String>,
    strokes_json: String,
) -> Result<AnnotationPackage, String> {
    CaptureManager::shared().save_annotation_package(&transcript, frame_paths, &strokes_json)
}
