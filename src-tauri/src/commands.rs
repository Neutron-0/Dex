//! Tauri IPC commands — bridge between the React frontend and the Rust backend.

use crate::brain::CloudApi;
use crate::config::Settings;
use crate::AppState;
use tauri::{AppHandle, Emitter, Manager, State};

/// Response returned to the frontend after a chat turn.
#[derive(serde::Serialize)]
pub struct ChatResponse {
    pub content: String,
    pub engine: String,
}

/// Load persisted settings from disk (via confy).
#[tauri::command]
pub fn load_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let settings = state
        .settings
        .lock()
        .map_err(|e| format!("lock poisoned: {e}"))?;
    Ok(settings.clone())
}

/// Persist settings to disk and rebuild the brain.
#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    settings.save().map_err(|e| format!("save failed: {e}"))?;
    let mut s = state
        .settings
        .lock()
        .map_err(|e| format!("lock poisoned: {e}"))?;
    *s = settings;
    Ok(())
}

/// Send a chat message to the cloud AI and stream tokens back as Tauri events.
///
/// Events emitted:
/// - `chat-token` { role: "speak", text: "..." } — per-chunk SSE token
/// - `chat-done`  { text: "..." } — final complete reply
/// - `chat-error` { message: "..." } — error occurred
#[tauri::command]
pub async fn send_chat(
    app: AppHandle,
    state: State<'_, AppState>,
    message: String,
) -> Result<ChatResponse, String> {
    let settings = {
        let s = state
            .settings
            .lock()
            .map_err(|e| format!("lock poisoned: {e}"))?;
        s.clone()
    };

    let brain = CloudApi::from_settings(&settings);

    // Emit thinking state
    let _ = app.emit("chat-thinking", ());

    // Stream the reply
    match brain.chat_stream(&message, &app).await {
        Ok(full_reply) => {
            let _ = app.emit("chat-done", serde_json::json!({ "text": full_reply }));
            Ok(ChatResponse {
                content: full_reply,
                engine: "cloud".to_string(),
            })
        }
        Err(e) => {
            let err_msg = format!("⚠️ Cloud request failed: {e}");
            let _ = app.emit("chat-error", serde_json::json!({ "message": &err_msg }));
            Ok(ChatResponse {
                content: err_msg,
                engine: "cloud".to_string(),
            })
        }
    }
}

/// Get the title of the currently focused (foreground) window.
#[tauri::command]
pub fn get_active_window_title() -> String {
    crate::os_integration::get_active_window_title()
}

/// Launch a program and return its PID.
#[tauri::command]
pub fn launch_app(target: String) -> Result<u32, String> {
    crate::os_integration::launch_app(&target)
}

/// Kill a process by name.
#[tauri::command]
pub fn kill_process(target: String) -> Result<(), String> {
    crate::os_integration::kill_process_by_name(&target)
}

/// Get the pet window's current position on screen.
#[tauri::command]
pub fn get_pet_position(app: AppHandle) -> Result<serde_json::Value, String> {
    if let Some(window) = app.get_webview_window("pet") {
        let pos = window
            .outer_position()
            .map_err(|e| format!("failed to get position: {e}"))?;
        Ok(serde_json::json!({ "x": pos.x, "y": pos.y }))
    } else {
        Err("pet window not found".to_string())
    }
}
