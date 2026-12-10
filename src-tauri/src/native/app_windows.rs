//! Lazy application windows.
//!
//! The dashboard used to be created at startup and kept hidden. A full
//! React + graph renderer costs several hundred MB even when invisible, which
//! is the difference between "runs on an 8 GB laptop" and "does not". The
//! window is therefore created on first use (tray, hotkey, widget button,
//! onboarding) and afterwards only hidden, so reopening is instant.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const MAIN_LABEL: &str = "main";

/// Return the dashboard window, creating it on first use.
pub fn ensure_main_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(win) = app.get_webview_window(MAIN_LABEL) {
        return Some(win);
    }

    let built = WebviewWindowBuilder::new(
        app,
        MAIN_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title("Dex — Ambient Assistant Dashboard")
    .inner_size(1280.0, 860.0)
    .min_inner_size(960.0, 640.0)
    .center()
    .build();

    match built {
        Ok(win) => {
            log::info!(target: "window", "dashboard window created on demand");
            Some(win)
        }
        Err(err) => {
            log::error!(target: "window", "failed to create dashboard window: {err}");
            eprintln!("[Dex] Failed to create main window: {err}");
            None
        }
    }
}

/// Show and focus the dashboard, creating it if needed.
pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = ensure_main_window(app) {
        if win.is_minimized().unwrap_or(false) {
            let _ = win.unminimize();
        }
        let _ = win.show();
        let _ = win.set_focus();
    }
}

/// Toggle dashboard visibility. Returns the resulting visibility.
pub fn toggle_main_window(app: &AppHandle) -> bool {
    if let Some(win) = ensure_main_window(app) {
        let visible = win.is_visible().unwrap_or(false);
        let minimized = win.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = win.hide();
            false
        } else {
            if minimized {
                let _ = win.unminimize();
            }
            let _ = win.show();
            let _ = win.set_focus();
            true
        }
    } else {
        false
    }
}
