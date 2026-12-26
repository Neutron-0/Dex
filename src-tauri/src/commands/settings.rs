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

#[tauri::command]
pub async fn llama_server_status() -> Result<crate::llama_server::LlamaServerStatus, String> {
    let s = load_settings();
    Ok(crate::llama_server::LlamaServerManager::shared().status(&s).await)
}

#[tauri::command]
pub async fn start_llama_server(
    settings: Option<AppSettings>,
) -> Result<crate::llama_server::LlamaServerStatus, String> {
    let s = settings.unwrap_or_else(load_settings);
    crate::llama_server::LlamaServerManager::shared()
        .start(&s)
        .await
}

#[tauri::command]
pub fn stop_llama_server() -> Result<crate::llama_server::LlamaServerStatus, String> {
    let mgr = crate::llama_server::LlamaServerManager::shared();
    mgr.stop();
    let s = load_settings();
    Ok(crate::llama_server::LlamaServerStatus {
        running: false,
        healthy: false,
        pid: None,
        port: s.llama_port,
        base_url: s.effective_base_url(),
        binary_path: crate::llama_server::LlamaServerManager::resolve_binary_path(&s.llama_binary_path)
            .to_string_lossy()
            .to_string(),
        model_path: s.llama_model_path,
        mmproj_path: s.llama_mmproj_path,
        ctx_size: s.llama_ctx_size,
        gpu_layers: s.llama_gpu_layers,
        restarts: 0,
        last_error: None,
    })
}

#[tauri::command]
pub async fn restart_llama_server(
    settings: Option<AppSettings>,
) -> Result<crate::llama_server::LlamaServerStatus, String> {
    let s = settings.unwrap_or_else(load_settings);
    crate::llama_server::LlamaServerManager::shared()
        .restart(&s)
        .await
}

#[tauri::command]
pub async fn list_mcp_tools() -> Result<Vec<crate::mcp::McpToolSpec>, String> {
    let s = load_settings();
    tokio::task::spawn_blocking(move || crate::mcp::discover_configured_mcp_tools(&s.mcp_servers))
        .await
        .map_err(|e| format!("MCP discovery panicked: {e}"))
}
