//! Lazy application windows.
//!
//! The dashboard used to be created at startup and kept hidden. A full
//! React + graph renderer costs several hundred MB even when invisible, which
//! is the difference between "runs on an 8 GB laptop" and "does not". The
//! window is therefore created on first use (tray, hotkey, widget button,
//! onboarding) and afterwards only hidden, so reopening is instant.
//!
//! Creation is serialized and the window is built hidden: the old flow
//! created it visible (Tauri's default) and `toggle` then read
//! `is_visible() == true` on the just-created window and immediately hid
//! it — the first Ctrl+Shift+D press flashed the dashboard and left it
//! closed. `toggle` now branches on existence captured BEFORE creation.

use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const MAIN_LABEL: &str = "main";
pub const SUMMON_LABEL: &str = "summon";

fn sanitize_tab(tab: Option<&str>) -> Option<&str> {
    tab.map(str::trim).filter(|t| {
        !t.is_empty()
            && t.len() <= 32
            && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    })
}

fn create_lock() -> &'static Mutex<()> {
    static LOCK: std::sync::OnceLock<Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// Return the dashboard window, creating it (hidden) on first use.
/// Serialized: concurrent first-use callers (tray + hotkey + widget)
/// previously raced check-then-build and the loser got a duplicate-label
/// build error despite the window existing.
pub fn ensure_main_window(app: &AppHandle) -> Option<WebviewWindow> {
    ensure_main_window_with_tab(app, None)
}

fn ensure_main_window_with_tab(app: &AppHandle, initial_tab: Option<&str>) -> Option<WebviewWindow> {
    if let Some(win) = app.get_webview_window(MAIN_LABEL) {
        return Some(win);
    }
    let _guard = create_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(win) = app.get_webview_window(MAIN_LABEL) {
        return Some(win);
    }

    let url = match sanitize_tab(initial_tab) {
        Some(t) => format!("index.html?tab={t}"),
        None => "index.html".to_string(),
    };

    let built = WebviewWindowBuilder::new(
        app,
        MAIN_LABEL,
        WebviewUrl::App(url.into()),
    )
    .title("Dex — Ambient Assistant Dashboard")
    .inner_size(1280.0, 860.0)
    .min_inner_size(960.0, 640.0)
    .center()
    .visible(false)
    .build();

    match built {
        Ok(win) => {
            log::info!(target: "window", "dashboard window created on demand (hidden)");
            Some(win)
        }
        Err(err) => {
            log::error!(target: "window", "failed to create dashboard window: {err}");
            // A concurrent creator may have won the race outside the lock
            // (e.g. tauri.conf.json windows): prefer the existing window.
            app.get_webview_window(MAIN_LABEL)
        }
    }
}

fn raise(win: &WebviewWindow) -> bool {
    if win.is_minimized().unwrap_or(false) {
        if let Err(e) = win.unminimize() {
            log::warn!(target: "window", "dashboard unminimize failed: {e}");
        }
    }
    if let Err(e) = win.show() {
        log::warn!(target: "window", "dashboard show failed: {e}");
        return false;
    }
    if let Err(e) = win.set_focus() {
        log::warn!(target: "window", "dashboard focus failed: {e}");
    }
    win.is_visible().unwrap_or(false)
}

/// Show and focus the dashboard, creating it if needed.
pub fn show_main_window(app: &AppHandle) {
    show_main_window_tab(app, None);
}

/// Show and focus the dashboard, optionally navigating to `tab`.
/// Passing the tab into lazy creation (`index.html?tab=...`) avoids the
/// first-open race where `emit_to("main", ...)` fires before `AppLayout`
/// mounts its listener.
pub fn show_main_window_tab(app: &AppHandle, tab: Option<&str>) {
    let already_exists = app.get_webview_window(MAIN_LABEL).is_some();
    if let Some(win) = ensure_main_window_with_tab(app, tab) {
        raise(&win);
        if already_exists {
            if let Some(t) = sanitize_tab(tab) {
                let _ = app.emit_to(MAIN_LABEL, "dex:navigate-tab", t);
            }
        }
    }
}

/// Toggle dashboard visibility. Returns the RESULTING visibility
/// (verified after the operation, not the intended one).
pub fn toggle_main_window(app: &AppHandle) -> bool {
    match app.get_webview_window(MAIN_LABEL) {
        None => {
            // First press creates (hidden) and shows — it must not hide
            // the freshly created window.
            match ensure_main_window(app) {
                Some(win) => raise(&win),
                None => false,
            }
        }
        Some(win) => {
            let visible = win.is_visible().unwrap_or(false);
            let minimized = win.is_minimized().unwrap_or(false);
            if visible && !minimized {
                match win.hide() {
                    Ok(()) => false,
                    Err(e) => {
                        log::warn!(target: "window", "dashboard hide failed: {e}");
                        win.is_visible().unwrap_or(true)
                    }
                }
            } else {
                raise(&win)
            }
        }
    }
}

/// Return the always-on-top Summon bar window, creating it (hidden) on first use.
pub fn ensure_summon_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(win) = app.get_webview_window(SUMMON_LABEL) {
        return Some(win);
    }
    let _guard = create_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(win) = app.get_webview_window(SUMMON_LABEL) {
        return Some(win);
    }

    let built = WebviewWindowBuilder::new(
        app,
        SUMMON_LABEL,
        WebviewUrl::App("index.html?window=summon".into()),
    )
    .title("Dex")
    .inner_size(620.0, 420.0)
    .min_inner_size(520.0, 300.0)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(true)
    .center()
    .visible(false)
    .build();

    match built {
        Ok(win) => {
            log::info!(target: "window", "summon bar window created on demand (hidden)");
            Some(win)
        }
        Err(err) => {
            log::error!(target: "window", "failed to create summon bar window: {err}");
            app.get_webview_window(SUMMON_LABEL)
        }
    }
}

/// Toggle the always-on-top Summon bar window.
pub fn toggle_summon_window(app: &AppHandle) -> bool {
    match app.get_webview_window(SUMMON_LABEL) {
        None => match ensure_summon_window(app) {
            Some(win) => raise(&win),
            None => false,
        },
        Some(win) => {
            if win.is_visible().unwrap_or(false) {
                let _ = win.hide();
                false
            } else {
                raise(&win)
            }
        }
    }
}

/// Hide the Summon bar window if open.
pub fn hide_summon_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(SUMMON_LABEL) {
        let _ = win.hide();
    }
}
