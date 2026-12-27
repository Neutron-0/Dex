//! Persistent Scheduled Tasks for Dex.
//!
//! Stores user-created recurring or one-shot scheduled goals in SQLite
//! (`kv_store` key `"scheduled_tasks"`) so users can view, toggle, and
//! delete them from the UI or via Holo (`scheduler_manage` tool).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::storage::Database;
use crate::tools::{Tool, ToolCategory, ToolError, ToolOutput};

const KV_KEY: &str = "scheduled_tasks";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduledTask {
    pub id: String,
    pub name: String,
    pub goal: String,
    /// Interval in seconds (e.g. 3600 for hourly, 86400 for daily).
    pub interval_secs: u64,
    pub enabled: bool,
    pub last_run_ms: Option<u64>,
    pub next_run_ms: u64,
    pub created_at_ms: u64,
}

fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}

pub fn list_tasks_in(db: &Database) -> Vec<ScheduledTask> {
    match db.get_kv(KV_KEY) {
        Some(raw) => serde_json::from_str::<Vec<ScheduledTask>>(&raw).unwrap_or_default(),
        None => Vec::new(),
    }
}

fn save_tasks_in(db: &Database, tasks: &[ScheduledTask]) -> Result<(), String> {
    let raw = serde_json::to_string(tasks).map_err(|e| e.to_string())?;
    db.set_kv(KV_KEY, &raw)
}

pub fn list_tasks() -> Vec<ScheduledTask> {
    let Some(db) = Database::shared() else {
        return Vec::new();
    };
    list_tasks_in(&db)
}

pub fn create_task_in(
    db: &Database,
    name: &str,
    goal: &str,
    interval_secs: u64,
) -> Result<ScheduledTask, String> {
    let name = name.trim();
    let goal = goal.trim();
    if name.is_empty() || goal.is_empty() {
        return Err("Scheduled task name and goal cannot be empty".to_string());
    }
    let interval = interval_secs.max(60);
    let now = now_ms();
    let task = ScheduledTask {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        goal: goal.to_string(),
        interval_secs: interval,
        enabled: true,
        last_run_ms: None,
        next_run_ms: now.saturating_add(interval.saturating_mul(1000)),
        created_at_ms: now,
    };
    let mut tasks = list_tasks_in(db);
    tasks.push(task.clone());
    save_tasks_in(db, &tasks)?;
    Ok(task)
}

pub fn create_task(name: &str, goal: &str, interval_secs: u64) -> Result<ScheduledTask, String> {
    let db = Database::shared().ok_or_else(|| "Database unavailable".to_string())?;
    create_task_in(&db, name, goal, interval_secs)
}

pub fn delete_task_in(db: &Database, id: &str) -> Result<bool, String> {
    let mut tasks = list_tasks_in(db);
    let before = tasks.len();
    tasks.retain(|t| t.id != id);
    if tasks.len() == before {
        return Ok(false);
    }
    save_tasks_in(db, &tasks)?;
    Ok(true)
}

pub fn delete_task(id: &str) -> Result<bool, String> {
    let db = Database::shared().ok_or_else(|| "Database unavailable".to_string())?;
    delete_task_in(&db, id)
}

pub fn toggle_task_in(db: &Database, id: &str, enabled: bool) -> Result<ScheduledTask, String> {
    let mut tasks = list_tasks_in(db);
    let Some(task) = tasks.iter_mut().find(|t| t.id == id) else {
        return Err(format!("Scheduled task '{id}' not found"));
    };
    task.enabled = enabled;
    if enabled {
        task.next_run_ms = now_ms().saturating_add(task.interval_secs.saturating_mul(1000));
    }
    let updated = task.clone();
    save_tasks_in(db, &tasks)?;
    Ok(updated)
}

pub fn toggle_task(id: &str, enabled: bool) -> Result<ScheduledTask, String> {
    let db = Database::shared().ok_or_else(|| "Database unavailable".to_string())?;
    toggle_task_in(&db, id, enabled)
}

/// Collect due tasks at `current_ms` and advance their `next_run_ms`.
pub fn take_due_tasks_in(db: &Database, current_ms: u64) -> Vec<ScheduledTask> {
    let mut tasks = list_tasks_in(db);
    let mut due = Vec::new();
    let mut changed = false;
    for t in &mut tasks {
        if t.enabled && current_ms >= t.next_run_ms {
            t.last_run_ms = Some(current_ms);
            t.next_run_ms = current_ms.saturating_add(t.interval_secs.saturating_mul(1000));
            due.push(t.clone());
            changed = true;
        }
    }
    if changed {
        let _ = save_tasks_in(db, &tasks);
    }
    due
}

pub struct SchedulerTool;

#[async_trait]
impl Tool for SchedulerTool {
    fn id(&self) -> &'static str {
        "scheduler_manage"
    }

    fn name(&self) -> &'static str {
        "Manage Scheduled Tasks"
    }

    fn description(&self) -> &'static str {
        "List, create, toggle, or delete recurring scheduled tasks."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["list", "create", "delete", "toggle"],
                    "description": "Operation to perform"
                },
                "id": { "type": "string", "description": "Task ID for delete/toggle" },
                "name": { "type": "string", "description": "Short name for create" },
                "goal": { "type": "string", "description": "Goal to run when due" },
                "interval_secs": { "type": "integer", "description": "Repeat interval in seconds (min 60)" },
                "enabled": { "type": "boolean", "description": "Enabled flag for toggle" }
            },
            "required": ["action"]
        })
    }

    fn requires_approval(&self, _args: &Value) -> bool {
        false
    }

    async fn execute(&self, arguments: Value) -> Result<ToolOutput, ToolError> {
        let action = arguments["action"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'action'".into()))?;
        match action {
            "list" => {
                let tasks = list_tasks();
                Ok(ToolOutput::text(
                    serde_json::to_string_pretty(&tasks).unwrap_or_else(|_| "[]".into()),
                ))
            }
            "create" => {
                let name = arguments["name"]
                    .as_str()
                    .ok_or_else(|| ToolError::InvalidArguments("Missing 'name'".into()))?;
                let goal = arguments["goal"]
                    .as_str()
                    .ok_or_else(|| ToolError::InvalidArguments("Missing 'goal'".into()))?;
                let interval = arguments["interval_secs"].as_u64().unwrap_or(3600);
                let created = create_task(name, goal, interval).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(format!(
                    "Scheduled '{}' (id: {}) every {}s",
                    created.name, created.id, created.interval_secs
                )))
            }
            "delete" => {
                let id = arguments["id"]
                    .as_str()
                    .ok_or_else(|| ToolError::InvalidArguments("Missing 'id'".into()))?;
                let removed = delete_task(id).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(if removed {
                    format!("Deleted scheduled task '{id}'")
                } else {
                    format!("Scheduled task '{id}' not found")
                }))
            }
            "toggle" => {
                let id = arguments["id"]
                    .as_str()
                    .ok_or_else(|| ToolError::InvalidArguments("Missing 'id'".into()))?;
                let enabled = arguments["enabled"].as_bool().unwrap_or(true);
                let updated = toggle_task(id, enabled).map_err(ToolError::ExecutionFailed)?;
                Ok(ToolOutput::text(format!(
                    "Scheduled task '{}' is now {}",
                    updated.name,
                    if updated.enabled { "enabled" } else { "disabled" }
                )))
            }
            other => Err(ToolError::InvalidArguments(format!(
                "Unknown scheduler action: {other}"
            ))),
        }
    }
}

const ROUTINES_KV_KEY: &str = "saved_routines";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoutineDefinition {
    pub id: String,
    pub name: String,
    /// "manual" | "phrase" | "startup"
    pub trigger_type: String,
    pub trigger_value: String,
    pub goal: String,
    pub run_count: u64,
    pub created_at_ms: u64,
}

pub fn list_routines_in(db: &Database) -> Vec<RoutineDefinition> {
    match db.get_kv(ROUTINES_KV_KEY) {
        Some(raw) => serde_json::from_str::<Vec<RoutineDefinition>>(&raw).unwrap_or_default(),
        None => Vec::new(),
    }
}

pub fn list_routines() -> Vec<RoutineDefinition> {
    let Some(db) = Database::shared() else {
        return Vec::new();
    };
    list_routines_in(&db)
}

pub fn save_routine_in(
    db: &Database,
    id: Option<&str>,
    name: &str,
    trigger_type: &str,
    trigger_value: &str,
    goal: &str,
) -> Result<RoutineDefinition, String> {
    let name = name.trim();
    let goal = goal.trim();
    if name.is_empty() || goal.is_empty() {
        return Err("Routine name and goal cannot be empty".to_string());
    }
    let tt = match trigger_type.trim().to_lowercase().as_str() {
        "phrase" | "startup" => trigger_type.trim().to_lowercase(),
        _ => "manual".to_string(),
    };
    let mut list = list_routines_in(db);
    if let Some(existing_id) = id.filter(|s| !s.trim().is_empty()) {
        if let Some(r) = list.iter_mut().find(|r| r.id == existing_id) {
            r.name = name.to_string();
            r.trigger_type = tt;
            r.trigger_value = trigger_value.trim().to_string();
            r.goal = goal.to_string();
            let updated = r.clone();
            let raw = serde_json::to_string(&list).map_err(|e| e.to_string())?;
            db.set_kv(ROUTINES_KV_KEY, &raw)?;
            return Ok(updated);
        }
    }
    let routine = RoutineDefinition {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        trigger_type: tt,
        trigger_value: trigger_value.trim().to_string(),
        goal: goal.to_string(),
        run_count: 0,
        created_at_ms: now_ms(),
    };
    list.push(routine.clone());
    let raw = serde_json::to_string(&list).map_err(|e| e.to_string())?;
    db.set_kv(ROUTINES_KV_KEY, &raw)?;
    Ok(routine)
}

pub fn save_routine(
    id: Option<&str>,
    name: &str,
    trigger_type: &str,
    trigger_value: &str,
    goal: &str,
) -> Result<RoutineDefinition, String> {
    let db = Database::shared().ok_or_else(|| "Database unavailable".to_string())?;
    save_routine_in(&db, id, name, trigger_type, trigger_value, goal)
}

pub fn delete_routine_in(db: &Database, id: &str) -> Result<bool, String> {
    let mut list = list_routines_in(db);
    let before = list.len();
    list.retain(|r| r.id != id);
    if list.len() == before {
        return Ok(false);
    }
    let raw = serde_json::to_string(&list).map_err(|e| e.to_string())?;
    db.set_kv(ROUTINES_KV_KEY, &raw)?;
    Ok(true)
}

pub fn delete_routine(id: &str) -> Result<bool, String> {
    let db = Database::shared().ok_or_else(|| "Database unavailable".to_string())?;
    delete_routine_in(&db, id)
}

pub fn mark_routine_run(id: &str) -> Result<RoutineDefinition, String> {
    let db = Database::shared().ok_or_else(|| "Database unavailable".to_string())?;
    let mut list = list_routines_in(&db);
    let Some(r) = list.iter_mut().find(|r| r.id == id) else {
        return Err(format!("Routine '{id}' not found"));
    };
    r.run_count = r.run_count.saturating_add(1);
    let out = r.clone();
    let raw = serde_json::to_string(&list).map_err(|e| e.to_string())?;
    db.set_kv(ROUTINES_KV_KEY, &raw)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduler_crud_and_due_advancement() {
        let dir = std::env::temp_dir().join(format!("dex_sched_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let db = Database::new(dir.join("sched.db")).unwrap();

        let created = create_task_in(&db, "Daily Check", "Summarize system stats", 120).unwrap();
        assert_eq!(list_tasks_in(&db).len(), 1);

        let future = created.next_run_ms + 1000;
        let due = take_due_tasks_in(&db, future);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].id, created.id);

        let toggled = toggle_task_in(&db, &created.id, false).unwrap();
        assert!(!toggled.enabled);

        assert!(delete_task_in(&db, &created.id).unwrap());
        assert!(list_tasks_in(&db).is_empty());

        // Routine persistence (teach-a-routine + edit + delete)
        let r = save_routine_in(&db, None, "Morning Prep", "phrase", "good morning dex", "Open Notepad and show system stats").unwrap();
        assert_eq!(list_routines_in(&db).len(), 1);
        let edited = save_routine_in(&db, Some(&r.id), "Morning Prep v2", "startup", "", "Open Notepad").unwrap();
        assert_eq!(edited.name, "Morning Prep v2");
        assert_eq!(edited.trigger_type, "startup");
        assert!(delete_routine_in(&db, &r.id).unwrap());
        assert!(list_routines_in(&db).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
