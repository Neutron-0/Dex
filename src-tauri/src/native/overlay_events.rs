//! Native Overlay Event Dispatcher
//!
//! Emits visual cursor pointers, element highlights, and HUD indicators to the transparent overlay window.

use std::sync::OnceLock;
use tauri::Emitter;

pub static APP_HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();

pub fn init_app_handle(handle: tauri::AppHandle) {
    let _ = APP_HANDLE.set(handle);
}

fn capped_label(label: Option<&str>, fallback: &str) -> String {
    // Labels can originate from bridge callers / element names — bound them
    // so a pathological string cannot flood the overlay DOM.
    let text = label.unwrap_or(fallback);
    text.chars().take(100).collect()
}

pub fn emit_overlay_point(x: i32, y: i32, label: Option<&str>) {
    if let Some(app) = APP_HANDLE.get() {
        let _ = app.emit("overlay:point", serde_json::json!({
            "x": x,
            "y": y,
            "label": capped_label(label, "Target")
        }));
    }
}

pub fn emit_overlay_highlight(x: i32, y: i32, width: i32, height: i32, label: Option<&str>) {
    if let Some(app) = APP_HANDLE.get() {
        let _ = app.emit("overlay:highlight", serde_json::json!({
            "x": x,
            "y": y,
            "width": width,
            "height": height,
            "label": capped_label(label, "Element")
        }));
    }
}

/// Push Set-of-Mark badges to the overlay window. Previously badges were
/// only returned as tool full_data, so the visual overlay never appeared
/// even though the spoken-number flow depended on it.
pub fn emit_overlay_badges(badges: &[crate::native::som::SomBadge]) {
    if let Some(app) = APP_HANDLE.get() {
        if let Ok(payload) = serde_json::to_value(badges) {
            let _ = app.emit("overlay:badges", payload);
        }
    }
}
