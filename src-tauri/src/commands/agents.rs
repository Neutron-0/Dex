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
    let guard = monitor.lock().await;
    Ok(guard.detect_installations())
}
