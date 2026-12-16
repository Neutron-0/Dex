//! System & Windows IPC Commands

use crate::native::pet_window;
use crate::native::win32::{self, SystemStats, WindowInfo};
use tauri::AppHandle;

#[tauri::command]
pub fn hide_pet_window(app: AppHandle) -> Result<(), String> {
    pet_window::hide_pet_window(&app)
}

#[tauri::command]
pub fn pet_drag_start(app: AppHandle) -> Result<(), String> {
    pet_window::start_pet_drag(&app)
}

#[tauri::command]
pub fn pet_drag_end() {
    pet_window::end_pet_drag();
}

#[tauri::command]
pub fn pet_window_geometry(
    app: AppHandle,
) -> Result<pet_window::PetGeometry, String> {
    pet_window::pet_window_geometry(&app)
}

#[tauri::command]
pub fn get_system_stats() -> SystemStats {
    win32::get_system_stats()
}

#[tauri::command]
pub fn list_desktop_windows() -> Vec<WindowInfo> {
    win32::list_windows()
}

#[tauri::command]
pub fn show_main_window(app: AppHandle, tab: Option<String>) -> Result<(), String> {
    crate::native::app_windows::show_main_window_tab(&app, tab.as_deref());
    Ok(())
}
