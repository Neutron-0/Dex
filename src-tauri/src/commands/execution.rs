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
    let _ = crate::approval::ApprovalService::shared().resolve(
        &step_id,
        crate::approval::ApprovalChannel::OnScreen,
        approved,
    );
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

#[tauri::command]
pub async fn get_action_log(limit: Option<usize>) -> Result<Vec<String>, String> {
    Ok(crate::approval::read_action_log(limit.unwrap_or(100)))
}

#[tauri::command]
pub async fn get_pending_approvals() -> Result<Vec<crate::approval::ApprovalRequest>, String> {
    Ok(crate::approval::ApprovalService::shared().list_pending())
}

#[tauri::command]
pub async fn kill_switch_stop(
    runtime: State<'_, ExecutionRuntime>,
    tts: State<'_, crate::commands::voice::NativeTtsHandle>,
    voice: State<'_, crate::commands::voice::VoicePipelineHandle>,
) -> Result<(), String> {
    crate::approval::record_action_log("KILL_SWITCH: user triggered emergency stop");
    tts.0.stop().await;
    let _ = runtime.cancel_all_active().await;
    let mut pipeline = voice.0.lock().await;
    pipeline.barge_in_stop();
    Ok(())
}
