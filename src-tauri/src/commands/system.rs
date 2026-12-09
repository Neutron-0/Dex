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

fn restore_and_focus(win: &tauri::WebviewWindow) {
    if win.is_minimized().unwrap_or(false) {
        let _ = win.unminimize();
    }
    let _ = win.show();
    let _ = win.set_focus();
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        restore_and_focus(&win);
        Ok(())
    } else {
        Err("Main window not found".to_string())
    }
}

#[tauri::command]
pub fn hide_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
        Ok(())
    } else {
        Err("Main window not found".to_string())
    }
}

#[tauri::command]
pub fn toggle_main_window(app: AppHandle) -> Result<bool, String> {
    if let Some(win) = app.get_webview_window("main") {
        let visible = win.is_visible().unwrap_or(false);
        let minimized = win.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = win.hide();
            Ok(false)
        } else {
            restore_and_focus(&win);
            Ok(true)
        }
    } else {
        Err("Main window not found".to_string())
    }
}
