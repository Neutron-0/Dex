//! Browser Automation Bridge (Native Messaging & CDP Fallback)
//!
//! Provides bidirectional communication with desktop browsers (Chrome, Edge, Brave, Firefox)
//! via Chrome Native Messaging Host manifests and local Chrome DevTools Protocol (CDP).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BrowserTabInfo {
    pub id: String,
    pub title: String,
    pub url: String,
    pub is_active: bool,
    pub browser_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DomNodeInfo {
    pub node_id: String,
    pub tag_name: String,
    pub text_content: String,
    pub attributes: HashMap<String, String>,
    pub selector: String,
    pub is_visible: bool,
    pub is_interactive: bool,
    pub bounding_box: Option<[f64; 4]>, // [x, y, width, height]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BrowserAction {
    Click { selector: String },
    Type { selector: String, text: String, clear_first: bool },
    Scroll { delta_x: f64, delta_y: f64 },
    Navigate { url: String },
    SwitchTab { tab_id: String },
    NewTab { url: String },
    CloseTab { tab_id: String },
    EvaluateScript { script: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserActionResult {
    pub success: bool,
    pub message: String,
    pub output_data: Option<serde_json::Value>,
}

/// Browser Bridge Manager providing Native Messaging Host manifests and native browser actuation
#[derive(Clone, Default)]
pub struct BrowserBridge;

impl BrowserBridge {
    pub fn new() -> Self {
        Self
    }

    /// Generate Chrome Native Messaging Host JSON manifest
    pub fn generate_chrome_manifest(host_name: &str, binary_path: &str, allowed_extension_id: &str) -> String {
        let manifest = serde_json::json!({
            "name": host_name,
            "description": "Dex Zero-Touch Desktop Assistant Browser Bridge",
            "path": binary_path,
            "type": "stdio",
            "allowed_origins": [
                format!("chrome-extension://{allowed_extension_id}/")
            ]
        });
        serde_json::to_string_pretty(&manifest).unwrap_or_default()
    }

    /// Generate Opera / Opera GX Native Messaging Host JSON manifest
    pub fn generate_opera_manifest(host_name: &str, binary_path: &str, allowed_extension_id: &str) -> String {
        let manifest = serde_json::json!({
            "name": host_name,
            "description": "Dex Zero-Touch Desktop Assistant Browser Bridge for Opera GX",
            "path": binary_path,
            "type": "stdio",
            "allowed_origins": [
                format!("chrome-extension://{allowed_extension_id}/")
            ]
        });
        serde_json::to_string_pretty(&manifest).unwrap_or_default()
    }

    /// List currently open browser windows across Opera GX, Chrome, Edge, Firefox, Brave
    pub fn list_tabs(&self) -> Vec<BrowserTabInfo> {
        let windows = crate::native::win32::list_windows();
        let mut tabs = Vec::new();
        for w in windows {
            let lower = w.title.to_lowercase();
            let proc = w.process_name.to_lowercase();

            let is_browser = proc == "opera.exe"
                || proc == "chrome.exe"
                || proc == "msedge.exe"
                || proc == "brave.exe"
                || proc == "firefox.exe"
                || lower.contains(" - opera")
                || lower.contains("opera gx")
                || lower.contains(" - google chrome")
                || lower.contains(" - microsoft edge")
                || lower.contains(" - brave")
                || lower.contains(" - mozilla firefox")
                || lower.ends_with("chrome")
                || lower.ends_with("edge")
                || lower.ends_with("firefox")
                || lower.ends_with("brave");

            if is_browser {
                let browser_type = if proc == "opera.exe" || lower.contains("opera") {
                    "Opera GX"
                } else if proc == "msedge.exe" || lower.contains("edge") {
                    "Edge"
                } else if proc == "firefox.exe" || lower.contains("firefox") {
                    "Firefox"
                } else if proc == "brave.exe" || lower.contains("brave") {
                    "Brave"
                } else {
                    "Chrome"
                };

                tabs.push(BrowserTabInfo {
                    id: format!("hwnd_{}", w.hwnd),
                    title: w.title.clone(),
                    url: String::new(),
                    is_active: !w.minimized,
                    browser_type: browser_type.to_string(),
                });
            }
        }
        tabs
    }

    /// Retrieve interactive DOM accessibility tree for the active page
    pub fn get_active_dom_tree(&self, _query: Option<&str>) -> Vec<DomNodeInfo> {
        // When CDP is disconnected, return empty tree without fake mockup nodes
        Vec::new()
    }

    /// Execute a real browser actuation command
    pub fn actuate(&self, action: BrowserAction) -> Result<BrowserActionResult, String> {
        match action {
            BrowserAction::Click { selector } => {
                if let Ok(elements) = crate::native::uia::UiAutomationEngine::get_active_window_elements() {
                    let lower = selector.to_lowercase();
                    if let Some(el) = elements.into_iter().find(|e| e.name.to_lowercase().contains(&lower) || e.id.contains(&selector)) {
                        let (cx, cy) = el.bounds.center();
                        crate::native::win32::move_cursor_to(cx, cy);
                        crate::native::win32::click_mouse()?;
                        return Ok(BrowserActionResult {
                            success: true,
                            message: format!("Clicked '{}' at physical screen position ({}, {}) via UI Automation", el.name, cx, cy),
                            output_data: Some(serde_json::json!({ "x": cx, "y": cy, "target": el.name })),
                        });
                    }
                }
                Err(format!("Direct DOM element click on '{selector}' requires a Chromium browser started with --remote-debugging-port=9222. Alternatively, use 'vlm_visual_ground' or 'computer' left_click to click on screen visually."))
            }
            BrowserAction::Type { selector, text, clear_first: _ } => {
                // The fallback must target the element: typing into
                // whatever has foreground focus (terminal/chat) while
                // reporting a DOM fill is a wrong-target hazard. Resolve
                // the element via UIA, click to focus it, then type;
                // refuse when it cannot be found (CDP would be needed).
                if let Ok(elements) = crate::native::uia::UiAutomationEngine::get_active_window_elements() {
                    let lower = selector.to_lowercase();
                    if let Some(el) = elements.into_iter().find(|e| e.name.to_lowercase().contains(&lower) || e.id.contains(&selector)) {
                        let (cx, cy) = el.bounds.center();
                        crate::native::win32::move_cursor_to(cx, cy);
                        crate::native::win32::click_mouse()?;
                        crate::native::win32::type_text(&text)?;
                        return Ok(BrowserActionResult {
                            success: true,
                            message: format!("Typed {} characters into '{}' via UI Automation focus", text.len(), el.name),
                            output_data: Some(serde_json::json!({ "chars_typed": text.len(), "target": el.name })),
                        });
                    }
                }
                Err(format!("Direct DOM typing into '{selector}' requires a Chromium browser started with --remote-debugging-port=9222 (element not found via UI Automation)."))
            }
            BrowserAction::Scroll { delta_x: _, delta_y } => {
                let lines = (delta_y / 100.0).clamp(-15.0, 15.0) as i32;
                crate::native::win32::scroll_mouse(lines)?;
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Scrolled active page by {lines} lines"),
                    output_data: None,
                })
            }
            BrowserAction::Navigate { url } | BrowserAction::NewTab { url } => {
                let trimmed = url.trim();
                if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
                    return Err(format!("Invalid browser navigation URL '{}': only http:// and https:// URLs are permitted", url));
                }
                // Report a failed shell hand-off instead of claiming the
                // browser navigated when it never opened.
                crate::native::win32::shell_open(trimmed)?;
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Launched browser navigating to '{url}'"),
                    output_data: Some(serde_json::json!({ "url": url })),
                })
            }
            BrowserAction::SwitchTab { tab_id } => {
                let windows = crate::native::win32::list_windows();
                if let Some(target) = windows.iter().find(|w| {
                    format!("hwnd_{}", w.hwnd) == tab_id
                        || w.title.to_lowercase().contains(&tab_id.to_lowercase())
                        || w.process_name.to_lowercase().contains(&tab_id.to_lowercase())
                }) {
                    crate::native::win32::focus_window(&target.title)?;
                    Ok(BrowserActionResult {
                        success: true,
                        message: format!("Switched focus to browser window '{}'", target.title),
                        output_data: None,
                    })
                } else {
                    Err(format!("Browser window '{tab_id}' not found"))
                }
            }
            BrowserAction::CloseTab { tab_id } => {
                let windows = crate::native::win32::list_windows();
                if let Some(target) = windows.iter().find(|w| format!("hwnd_{}", w.hwnd) == tab_id || w.title.contains(&tab_id)) {
                    crate::native::win32::close_window(&target.title)?;
                    Ok(BrowserActionResult {
                        success: true,
                        message: format!("Closed browser window '{}'", target.title),
                        output_data: None,
                    })
                } else {
                    Err(format!("Browser window '{tab_id}' not found to close"))
                }
            }
            BrowserAction::EvaluateScript { script } => {
                Err(format!("Script evaluation requires Chrome started with --remote-debugging-port=9222 (script length {} chars)", script.len()))
            }
        }
    }
}
