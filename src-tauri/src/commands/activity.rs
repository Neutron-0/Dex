//! Tauri IPC Commands for Activity Timeline

use crate::activity::{ActivityItem, TimelineStore};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_timeline_snapshot(
    limit: Option<usize>,
    timeline: State<'_, Arc<TimelineStore>>,
) -> Result<Vec<ActivityItem>, String> {
    Ok(timeline.get_snapshot(limit.unwrap_or(100)))
}

#[tauri::command]
pub async fn clear_timeline(
    timeline: State<'_, Arc<TimelineStore>>,
) -> Result<(), String> {
    timeline.clear();
    Ok(())
}
