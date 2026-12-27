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

#[tauri::command]
pub async fn list_routines() -> Result<Vec<crate::scheduler::RoutineDefinition>, String> {
    Ok(crate::scheduler::list_routines())
}

#[tauri::command]
pub async fn save_routine(
    id: Option<String>,
    name: String,
    trigger_type: String,
    trigger_value: String,
    goal: String,
) -> Result<crate::scheduler::RoutineDefinition, String> {
    crate::scheduler::save_routine(id.as_deref(), &name, &trigger_type, &trigger_value, &goal)
}

#[tauri::command]
pub async fn delete_routine(id: String) -> Result<bool, String> {
    crate::scheduler::delete_routine(&id)
}

#[tauri::command]
pub async fn run_routine(
    id: String,
    runtime: tauri::State<'_, crate::engine::ExecutionRuntime>,
) -> Result<String, String> {
    let routine = crate::scheduler::mark_routine_run(&id)?;
    runtime.start_execution(routine.goal).await
}
