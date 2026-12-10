//! System & Windows IPC Commands

use crate::native::pet_window::{self, PetWindowInfo};
use crate::native::win32::{self, SystemStats, WindowInfo};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn show_pet_window(app: AppHandle) -> Result<(), String> {
    pet_window::show_pet_window(&app)
}

#[tauri::command]
pub fn hide_pet_window(app: AppHandle) -> Result<(), String> {
    pet_window::hide_pet_window(&app)
}

#[tauri::command]
pub fn toggle_pet_window(app: AppHandle) -> Result<bool, String> {
    pet_window::toggle_pet_window(&app)
}

#[tauri::command]
pub fn get_pet_window_info(app: AppHandle) -> Result<PetWindowInfo, String> {
    pet_window::get_pet_window_info(&app)
}

#[tauri::command]
pub fn save_pet_window_position(x: i32, y: i32) -> Result<(), String> {
    pet_window::save_pet_position(x, y);
    Ok(())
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
pub fn show_main_window(app: AppHandle) -> Result<(), String> {
    crate::native::app_windows::show_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn hide_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn toggle_main_window(app: AppHandle) -> Result<bool, String> {
    Ok(crate::native::app_windows::toggle_main_window(&app))
}
