//! Execution IPC Commands

use tauri::State;
use crate::engine::{Execution, ExecutionRuntime, ExecutionSummary};

#[tauri::command]
pub async fn start_execution(
    goal: String,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<String, String> {
    runtime.start_execution(goal).await
}

/// Dry-run preview: build the plan and simulate every step without
/// dispatching any tool, so the user/agents can review would-be actions,
/// targets, and arguments before committing to a real run.
#[tauri::command]
pub async fn start_execution_dry_run(
    goal: String,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<String, String> {
    runtime.start_execution_with_options(goal, true).await
}

#[tauri::command]
pub async fn cancel_execution(
    execution_id: String,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<(), String> {
    runtime.cancel_execution(&execution_id).await
}

#[tauri::command]
pub async fn pause_execution(
    execution_id: String,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<(), String> {
    runtime.pause_execution(&execution_id).await
}

#[tauri::command]
pub async fn resume_execution(
    execution_id: String,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<(), String> {
    runtime.resume_execution(&execution_id).await
}

#[tauri::command]
pub async fn approve_step(
    execution_id: String,
    step_id: String,
    approved: bool,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<(), String> {
    runtime.approve_step(&execution_id, &step_id, approved).await
}

#[tauri::command]
pub async fn get_execution(
    execution_id: String,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<Option<Execution>, String> {
    Ok(runtime.get_execution(&execution_id).await)
}

/// Bounds accepted by get_execution_history. The runtime clamps again; this
/// keeps the IPC surface honest about its contract.
const MAX_HISTORY_LIMIT: usize = 200;

#[tauri::command]
pub async fn get_execution_history(
    limit: Option<usize>,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<Vec<ExecutionSummary>, String> {
    Ok(runtime.get_history(limit.unwrap_or(20).clamp(1, MAX_HISTORY_LIMIT)).await)
}

#[tauri::command]
pub async fn get_payload(
    execution_id: String,
    payload_key: String,
    runtime: State<'_, ExecutionRuntime>,
) -> Result<Option<serde_json::Value>, String> {
    if let Some(exec) = runtime.get_execution(&execution_id).await {
        Ok(exec.get_payload(&payload_key).cloned())
    } else {
        Ok(None)
    }
}
