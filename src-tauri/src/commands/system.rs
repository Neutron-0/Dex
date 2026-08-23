//! System & Windows IPC Commands

use crate::native::win32::{self, SystemStats, WindowInfo};

#[tauri::command]
pub fn get_system_stats() -> SystemStats {
    win32::get_system_stats()
}

#[tauri::command]
pub fn list_desktop_windows() -> Vec<WindowInfo> {
    win32::list_windows()
}
