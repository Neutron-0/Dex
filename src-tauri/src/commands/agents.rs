//! Tauri IPC Commands for External Agent Awareness

use crate::agents::{AgentInstallation, AgentMonitor, AgentSession};
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;

#[tauri::command]
pub async fn get_agent_sessions(
    monitor: State<'_, Arc<Mutex<AgentMonitor>>>,
) -> Result<Vec<AgentSession>, String> {
    let guard = monitor.lock().await;
    Ok(guard.get_sessions())
}

#[tauri::command]
pub async fn detect_agent_installations(
    monitor: State<'_, Arc<Mutex<AgentMonitor>>>,
) -> Result<Vec<AgentInstallation>, String> {
    let monitor = monitor.inner().clone();
    // Installation probing stats several directories and can stall on a slow
    // or disconnected drive. Offload it so the async workers (and the 3 s
    // observation ticker waiting on the same mutex) stay responsive.
    tokio::task::spawn_blocking(move || {
        let guard = monitor.blocking_lock();
        guard.detect_installations()
    })
    .await
    .map_err(|e| format!("Agent installation scan failed: {e}"))
}
