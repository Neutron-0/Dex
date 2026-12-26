//! Tauri IPC Command Handlers for Scheduled Tasks.

use crate::scheduler::ScheduledTask;

#[tauri::command]
pub async fn list_scheduled_tasks() -> Result<Vec<ScheduledTask>, String> {
    Ok(crate::scheduler::list_tasks())
}

#[tauri::command]
pub async fn create_scheduled_task(
    name: String,
    goal: String,
    interval_secs: u64,
) -> Result<ScheduledTask, String> {
    crate::scheduler::create_task(&name, &goal, interval_secs)
}

#[tauri::command]
pub async fn delete_scheduled_task(id: String) -> Result<bool, String> {
    crate::scheduler::delete_task(&id)
}

#[tauri::command]
pub async fn toggle_scheduled_task(
    id: String,
    enabled: bool,
) -> Result<ScheduledTask, String> {
    crate::scheduler::toggle_task(&id, enabled)
}
