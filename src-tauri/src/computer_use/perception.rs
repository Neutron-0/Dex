//! Unified Desktop Perception Engine
//!
//! Combines Win32 window/cursor/DPI metadata, Windows UI Automation (UIA),
//! Set-of-Mark (SOM) badges, Browser CDP/DOM nodes, and VLM visual grounding
//! into timestamped, staleness-checked `DesktopObservation` snapshots.

use crate::native::browser_bridge::BrowserBridge;
use crate::native::screen_capture;
use crate::native::som::SomOverlayMap;
use crate::native::uia::{UiAutomationEngine, UiControlType};
use crate::native::vlm_perception::{GroundingSource, VlmPerceptionEngine};
use crate::native::win32;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerceptionBackend {
    BrowserDom,
    UiAutomation,
    SetOfMark,
    Win32,
    VisionModel,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorMetrics {
    pub screen_width: i32,
    pub screen_height: i32,
    pub dpi_scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservedElement {
    pub id: String,
    pub name: String,
    pub role: String,
    pub bounds: WindowRect,
    pub center_x: i32,
    pub center_y: i32,
    pub is_interactive: bool,
    pub backend: PerceptionBackend,
    pub selector: Option<String>,
    pub som_number: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundedTarget {
    pub observation_id: String,
    pub label: String,
    pub confidence: f32,
    pub center_x: i32,
    pub center_y: i32,
    pub bounds: WindowRect,
    pub backend: PerceptionBackend,
    pub selector: Option<String>,
    pub som_number: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopObservation {
    pub observation_id: String,
    pub timestamp_ms: u64,
    pub active_hwnd: isize,
    pub active_title: String,
    pub active_process: String,
    pub is_browser: bool,
    pub window_rect: WindowRect,
    pub monitor: MonitorMetrics,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub frame_hash: Option<u64>,
    pub selected_backend: PerceptionBackend,
    pub elements: Vec<ObservedElement>,
    pub capture_latency_ms: u64,
}

impl DesktopObservation {
    /// Returns true if this observation is stale relative to a newer observation or TTL.
    pub fn is_stale_compared_to(&self, newer: &DesktopObservation, max_age_ms: u64) -> bool {
        if newer.timestamp_ms.saturating_sub(self.timestamp_ms) > max_age_ms {
            return true;
        }
        if self.active_hwnd != newer.active_hwnd {
            return true;
        }
        if self.active_title != newer.active_title {
            return true;
        }
        if self.window_rect != newer.window_rect {
            return true;
        }
        if let (Some(h1), Some(h2)) = (self.frame_hash, newer.frame_hash) {
            if h1 != h2 {
                return true;
            }
        }
        false
    }
}

pub struct UnifiedPerceptionEngine {
    vlm: VlmPerceptionEngine,
}

impl Default for UnifiedPerceptionEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl UnifiedPerceptionEngine {
    pub fn new() -> Self {
        Self {
            vlm: VlmPerceptionEngine::new(),
        }
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn is_browser_process(proc_name: &str) -> bool {
        let lower = proc_name.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "chrome.exe" | "msedge.exe" | "opera.exe" | "brave.exe" | "firefox.exe"
        )
    }

    /// Observe the current desktop using the most appropriate semantic backend first
    /// (Browser DOM -> UIA -> SOM -> Win32), avoiding unnecessary screenshots.
    pub async fn observe(&self, include_frame_hash: bool) -> DesktopObservation {
        let start = std::time::Instant::now();
        let obs_id = format!("obs_{}", uuid::Uuid::new_v4().simple());

        // 1. Active window & process metadata via Win32
        let windows = win32::list_windows();
        let active_title = Self::get_foreground_title();
        let matched_win = windows
            .iter()
            .find(|w| !active_title.is_empty() && w.title == active_title)
            .or_else(|| windows.first());

        let active_hwnd = matched_win.map(|w| w.hwnd).unwrap_or(0);
        let active_process = matched_win.map(|w| w.process_name.clone()).unwrap_or_default();
        let is_browser = Self::is_browser_process(&active_process);

        let (sw, sh) = Self::get_primary_screen_size();
        let dpi_scale = 1.0_f32;
        let (mouse_x, mouse_y) = Self::get_cursor_pos();

        let mut window_rect = WindowRect {
            left: 0,
            top: 0,
            width: sw,
            height: sh,
        };

        let mut elements = Vec::new();
        let mut selected_backend = PerceptionBackend::Win32;

        // 2. If browser is active, prefer CDP / BrowserBridge DOM elements
        if is_browser {
            let bridge = BrowserBridge::new();
            let dom_nodes = bridge.get_active_dom_tree(None);
            if !dom_nodes.is_empty() {
                selected_backend = PerceptionBackend::BrowserDom;
                for node in dom_nodes.into_iter().take(80) {
                    let bounds = if let Some([x, y, w, h]) = node.bounding_box {
                        WindowRect {
                            left: x as i32,
                            top: y as i32,
                            width: w as i32,
                            height: h as i32,
                        }
                    } else {
                        WindowRect {
                            left: 0,
                            top: 0,
                            width: 0,
                            height: 0,
                        }
                    };
                    elements.push(ObservedElement {
                        id: node.node_id,
                        name: node.text_content,
                        role: node.tag_name,
                        center_x: bounds.left + bounds.width / 2,
                        center_y: bounds.top + bounds.height / 2,
                        bounds,
                        is_interactive: node.is_interactive,
                        backend: PerceptionBackend::BrowserDom,
                        selector: Some(node.selector),
                        som_number: None,
                    });
                }
            }
        }

        // 3. Native UI Automation (fast 0-15ms) when DOM didn't populate elements
        if elements.is_empty() {
            if let Ok(uia_els) = UiAutomationEngine::get_active_window_elements() {
                if !uia_els.is_empty() {
                    selected_backend = PerceptionBackend::UiAutomation;
                    let som = SomOverlayMap::new();
                    let badges = som.generate_badges(&uia_els);

                    for (idx, el) in uia_els.iter().take(80).enumerate() {
                        let (cx, cy) = el.bounds.center();
                        let som_num = badges
                            .iter()
                            .find(|b| b.element_id == el.id)
                            .map(|b| b.number);
                        if idx == 0 && el.bounds.width > 0 && el.bounds.height > 0 {
                            window_rect = WindowRect {
                                left: el.bounds.left,
                                top: el.bounds.top,
                                width: el.bounds.width,
                                height: el.bounds.height,
                            };
                        }
                        let is_interactive = matches!(
                            el.control_type,
                            UiControlType::Button
                                | UiControlType::Edit
                                | UiControlType::CheckBox
                                | UiControlType::RadioButton
                                | UiControlType::ComboBox
                                | UiControlType::MenuItem
                                | UiControlType::Tab
                        );
                        elements.push(ObservedElement {
                            id: el.id.clone(),
                            name: el.name.clone(),
                            role: format!("{:?}", el.control_type),
                            bounds: WindowRect {
                                left: el.bounds.left,
                                top: el.bounds.top,
                                width: el.bounds.width,
                                height: el.bounds.height,
                            },
                            center_x: cx,
                            center_y: cy,
                            is_interactive,
                            backend: PerceptionBackend::UiAutomation,
                            selector: None,
                            som_number: som_num,
                        });
                    }
                }
            }
        }

        // 4. Optional lightweight frame hash only when requested (for staleness/visual change check)
        let frame_hash = if include_frame_hash {
            screen_capture::capture_active_window_jpeg_base64()
                .ok()
                .map(|(b64, _, x, y, w, h)| {
                    window_rect = WindowRect {
                        left: x,
                        top: y,
                        width: w,
                        height: h,
                    };
                    fnv1a_hash(b64.as_bytes())
                })
        } else {
            None
        };

        DesktopObservation {
            observation_id: obs_id,
            timestamp_ms: Self::now_ms(),
            active_hwnd,
            active_title,
            active_process,
            is_browser,
            window_rect,
            monitor: MonitorMetrics {
                screen_width: sw,
                screen_height: sh,
                dpi_scale,
            },
            mouse_x,
            mouse_y,
            frame_hash,
            selected_backend,
            elements,
            capture_latency_ms: start.elapsed().as_millis() as u64,
        }
    }

    /// Ground a target description against an existing observation first, falling back to VLM.
    pub async fn ground_target(
        &self,
        obs: &DesktopObservation,
        target_description: &str,
    ) -> Result<GroundedTarget, String> {
        let query = target_description.trim().to_ascii_lowercase();
        if query.is_empty() {
            return Err("Target description cannot be empty".to_string());
        }

        // 1. Match against grounded semantic elements in the current observation
        if let Some(el) = obs.elements.iter().find(|e| {
            let name_l = e.name.to_ascii_lowercase();
            let sel_l = e.selector.as_deref().unwrap_or("").to_ascii_lowercase();
            (!name_l.is_empty() && (name_l.contains(&query) || query.contains(&name_l)))
                || (!sel_l.is_empty() && sel_l.contains(&query))
                || e.som_number
                    .map(|n| query == format!("{n}") || query == format!("badge {n}") || query == format!("number {n}"))
                    .unwrap_or(false)
        }) {
            return Ok(GroundedTarget {
                observation_id: obs.observation_id.clone(),
                label: if el.name.is_empty() { el.role.clone() } else { el.name.clone() },
                confidence: 0.96,
                center_x: el.center_x,
                center_y: el.center_y,
                bounds: el.bounds.clone(),
                backend: el.backend,
                selector: el.selector.clone(),
                som_number: el.som_number,
            });
        }

        // 2. Fallback to VlmPerceptionEngine (UIA -> SOM -> VLM)
        let grounded = self.vlm.ground_element(target_description).await?;
        let backend = match grounded.source {
            GroundingSource::UiAutomation => PerceptionBackend::UiAutomation,
            GroundingSource::SetOfMarkGrid => PerceptionBackend::SetOfMark,
            GroundingSource::LocalVisionModel | GroundingSource::CloudVisionModel => {
                PerceptionBackend::VisionModel
            }
        };

        Ok(GroundedTarget {
            observation_id: obs.observation_id.clone(),
            label: grounded.label,
            confidence: grounded.confidence,
            center_x: grounded.screen_x,
            center_y: grounded.screen_y,
            bounds: WindowRect {
                left: grounded.screen_x - (grounded.width as i32 / 2),
                top: grounded.screen_y - (grounded.height as i32 / 2),
                width: grounded.width as i32,
                height: grounded.height as i32,
            },
            backend,
            selector: None,
            som_number: None,
        })
    }

    fn get_cursor_pos() -> (i32, i32) {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::Foundation::POINT;
            use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt).is_ok() {
                return (pt.x, pt.y);
            }
        }
        (0, 0)
    }

    fn get_foreground_title() -> String {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
            let fg = GetForegroundWindow();
            if !fg.0.is_null() {
                let mut buf = [0u16; 512];
                let len = GetWindowTextW(fg, &mut buf);
                if len > 0 {
                    return String::from_utf16_lossy(&buf[..len as usize]).trim().to_string();
                }
            }
        }
        String::new()
    }

    fn get_primary_screen_size() -> (i32, i32) {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
            let w = GetSystemMetrics(SM_CXSCREEN);
            let h = GetSystemMetrics(SM_CYSCREEN);
            if w > 0 && h > 0 {
                return (w, h);
            }
        }
        (1920, 1080)
    }
}

fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
