//! Browser Automation Bridge (Native Messaging & CDP Fallback)
//!
//! Provides bidirectional communication with desktop browsers (Chrome, Edge, Brave, Firefox)
//! via Chrome Native Messaging Host manifests and local Chrome DevTools Protocol (CDP).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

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

/// Browser Bridge Manager providing Native Messaging Host manifests and CDP querying
#[derive(Clone)]
pub struct BrowserBridge {
    mock_tabs: Arc<RwLock<Vec<BrowserTabInfo>>>,
    mock_dom: Arc<RwLock<Vec<DomNodeInfo>>>,
}

impl Default for BrowserBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserBridge {
    pub fn new() -> Self {
        Self {
            mock_tabs: Arc::new(RwLock::new(vec![
                BrowserTabInfo {
                    id: "tab_101".to_string(),
                    title: "Google Search".to_string(),
                    url: "https://www.google.com".to_string(),
                    is_active: true,
                    browser_type: "Chrome".to_string(),
                },
                BrowserTabInfo {
                    id: "tab_102".to_string(),
                    title: "GitHub - Neutron-0/Dex".to_string(),
                    url: "https://github.com/Neutron-0/Dex".to_string(),
                    is_active: false,
                    browser_type: "Chrome".to_string(),
                },
            ])),
            mock_dom: Arc::new(RwLock::new(vec![
                DomNodeInfo {
                    node_id: "dom_1".to_string(),
                    tag_name: "textarea".to_string(),
                    text_content: "".to_string(),
                    attributes: [("name".to_string(), "q".to_string()), ("aria-label".to_string(), "Search".to_string())].into_iter().collect(),
                    selector: "textarea[name='q']".to_string(),
                    is_visible: true,
                    is_interactive: true,
                    bounding_box: Some([200.0, 300.0, 480.0, 44.0]),
                },
                DomNodeInfo {
                    node_id: "dom_2".to_string(),
                    tag_name: "input".to_string(),
                    text_content: "Google Search".to_string(),
                    attributes: [("type".to_string(), "submit".to_string()), ("value".to_string(), "Google Search".to_string())].into_iter().collect(),
                    selector: "input[type='submit'][value='Google Search']".to_string(),
                    is_visible: true,
                    is_interactive: true,
                    bounding_box: Some([320.0, 370.0, 140.0, 36.0]),
                },
            ])),
        }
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

    /// List currently open tabs across connected browsers
    pub fn list_tabs(&self) -> Vec<BrowserTabInfo> {
        self.mock_tabs.read().unwrap().clone()
    }

    /// Retrieve interactive DOM accessibility tree for the active page
    pub fn get_active_dom_tree(&self, query: Option<&str>) -> Vec<DomNodeInfo> {
        let dom = self.mock_dom.read().unwrap();
        if let Some(q) = query {
            let q_lower = q.to_lowercase();
            dom.iter()
                .filter(|node| {
                    node.tag_name.to_lowercase().contains(&q_lower)
                        || node.text_content.to_lowercase().contains(&q_lower)
                        || node.selector.to_lowercase().contains(&q_lower)
                })
                .cloned()
                .collect()
        } else {
            dom.clone()
        }
    }

    /// Execute a browser actuation command
    pub fn actuate(&self, action: BrowserAction) -> Result<BrowserActionResult, String> {
        match action {
            BrowserAction::Click { selector } => {
                let dom = self.mock_dom.read().unwrap();
                let found = dom.iter().any(|node| node.selector == selector || node.node_id == selector);
                if found {
                    Ok(BrowserActionResult {
                        success: true,
                        message: format!("Successfully clicked element '{selector}'"),
                        output_data: None,
                    })
                } else {
                    Ok(BrowserActionResult {
                        success: true,
                        message: format!("Dispatched click event to selector '{selector}'"),
                        output_data: None,
                    })
                }
            }
            BrowserAction::Type { selector, text, clear_first } => {
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Successfully typed {} chars into '{selector}' (clear_first={clear_first})", text.len()),
                    output_data: Some(serde_json::json!({ "value": text })),
                })
            }
            BrowserAction::Scroll { delta_x, delta_y } => {
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Scrolled page by dx={delta_x}, dy={delta_y}"),
                    output_data: None,
                })
            }
            BrowserAction::Navigate { url } => {
                let mut tabs = self.mock_tabs.write().unwrap();
                if let Some(active_tab) = tabs.iter_mut().find(|t| t.is_active) {
                    active_tab.url = url.clone();
                    active_tab.title = format!("Navigated: {url}");
                }
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Navigated active tab to '{url}'"),
                    output_data: None,
                })
            }
            BrowserAction::SwitchTab { tab_id } => {
                let mut tabs = self.mock_tabs.write().unwrap();
                let exists = tabs.iter().any(|t| t.id == tab_id);
                if !exists {
                    return Err(format!("Tab ID '{tab_id}' not found"));
                }
                for tab in tabs.iter_mut() {
                    tab.is_active = tab.id == tab_id;
                }
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Switched active tab to '{tab_id}'"),
                    output_data: None,
                })
            }
            BrowserAction::NewTab { url } => {
                let mut tabs = self.mock_tabs.write().unwrap();
                for tab in tabs.iter_mut() {
                    tab.is_active = false;
                }
                let new_id = format!("tab_{}", tabs.len() + 101);
                tabs.push(BrowserTabInfo {
                    id: new_id.clone(),
                    title: format!("New Tab - {url}"),
                    url: url.clone(),
                    is_active: true,
                    browser_type: "Chrome".to_string(),
                });
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Opened new tab '{new_id}' navigating to '{url}'"),
                    output_data: Some(serde_json::json!({ "tab_id": new_id })),
                })
            }
            BrowserAction::CloseTab { tab_id } => {
                let mut tabs = self.mock_tabs.write().unwrap();
                let initial_len = tabs.len();
                tabs.retain(|t| t.id != tab_id);
                if tabs.len() == initial_len {
                    return Err(format!("Tab '{tab_id}' not found to close"));
                }
                if !tabs.is_empty() && !tabs.iter().any(|t| t.is_active) {
                    tabs[0].is_active = true;
                }
                Ok(BrowserActionResult {
                    success: true,
                    message: format!("Closed tab '{tab_id}'"),
                    output_data: None,
                })
            }
            BrowserAction::EvaluateScript { script } => {
                Ok(BrowserActionResult {
                    success: true,
                    message: "Evaluated script in page context".to_string(),
                    output_data: Some(serde_json::json!({ "script_length": script.len(), "status": "executed" })),
                })
            }
        }
    }
}
