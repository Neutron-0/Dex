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

        // 4. Optional lightweight frame hash only when requested (for staleness/visual change check).
        // Gated by the same ScreenCapture policy as every other capture:
        // a hash still requires capturing the user's screen, so disabled
        // shutter means no frame hash (verification then falls back to the
        // active-title change check).
        let frame_hash = if include_frame_hash
            && crate::privacy::PrivacyGate::shared()
                .check_access(&crate::privacy::ContextRequest::new(
                    crate::privacy::SignalType::ScreenCapture,
                    crate::privacy::PurposeTag::DirectTool,
                ))
                .is_ok()
        {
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

        // 1. Match against grounded semantic elements in the current observation.
        // Ranked scoring (exact > phrase > token) instead of first-substring:
        // the old `name.contains(query) || query.contains(name)` let a root
        // window titled "...settings.json" or a 1-char element name ("e")
        // win by enumeration order and get clicked at 0.96 confidence.
        // 1a. SOM badge number references keep top priority (bounds permitting).
        if let Some(el) = obs.elements.iter().find(|e| {
            e.bounds.width > 0
                && e.bounds.height > 0
                && e.som_number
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

        // 1b. Ranked name/selector match over elements with real bounds.
        let mut best: Option<(u8, &ObservedElement)> = None;
        let mut tied_labels: Vec<String> = Vec::new();
        for el in obs.elements.iter().filter(|e| e.bounds.width > 0 && e.bounds.height > 0) {
            let score = element_match_score(&query, el);
            match best {
                None if score > 0 => {
                    best = Some((score, el));
                    tied_labels.clear();
                }
                Some((bs, _bel)) if score > bs => {
                    best = Some((score, el));
                    tied_labels.clear();
                }
                Some((bs, bel))
                    if score == bs
                        && score >= MIN_NAME_MATCH_SCORE
                        && (el.center_x, el.center_y) != (bel.center_x, bel.center_y) =>
                {
                    tied_labels.push(el.name.clone());
                }
                _ => {}
            }
        }
        if let Some((score, el)) = best.filter(|(score, _)| *score >= MIN_NAME_MATCH_SCORE) {
            if !tied_labels.is_empty() {
                let this_label = if el.name.is_empty() { el.role.clone() } else { el.name.clone() };
                return Err(format!(
                    "Target '{target_description}' is ambiguous: multiple elements match equally ('{this_label}', {}). Refine the description.",
                    tied_labels.join("', '")
                ));
            }
            let confidence = confidence_for_score(score);
            return Ok(GroundedTarget {
                observation_id: obs.observation_id.clone(),
                label: if el.name.is_empty() { el.role.clone() } else { el.name.clone() },
                confidence,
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
        if grounded.confidence < crate::native::vlm_perception::MIN_VLM_CONFIDENCE {
            return Err(format!(
                "Target '{target_description}' grounding confidence {:.2} below minimum {:.2}; refusing to actuate on a guess",
                grounded.confidence,
                crate::native::vlm_perception::MIN_VLM_CONFIDENCE
            ));
        }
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

/// Minimum ranked-match score for name/token grounding to be actionable.
pub const MIN_NAME_MATCH_SCORE: u8 = 60;

fn confidence_for_score(score: u8) -> f32 {
    match score {
        100 => 0.98,
        85..=99 => 0.92,
        75..=84 => 0.88,
        65..=74 => 0.85,
        _ => 0.82,
    }
}

fn word_tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_lowercase())
        .collect()
}

/// True if `needle` occurs in `haystack` bounded by non-alphanumeric
/// characters (or string edges) — prevents "in" matching "settings".
fn contains_phrase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    hb.windows(nb.len()).any(|w| {
        if w != nb {
            return false;
        }
        let start = w.as_ptr() as usize - hb.as_ptr() as usize;
        let before_ok = start == 0 || !hb[start - 1].is_ascii_alphanumeric();
        let end = start + nb.len();
        let after_ok = end >= hb.len() || !hb[end].is_ascii_alphanumeric();
        before_ok && after_ok
    })
}

/// Ranked match score for one element against a (lowercased) query.
/// 0 = no match. Root Window elements never name-match: their "name" is
/// the window title, which is a context, not a clickable control.
pub fn element_match_score(query_l: &str, el: &ObservedElement) -> u8 {
    let name_l = el.name.trim().to_ascii_lowercase();
    let role_l = el.role.trim().to_ascii_lowercase();
    if role_l == "window" {
        return 0;
    }
    if !name_l.is_empty() {
        if name_l == query_l {
            return 100;
        }
        if name_l.len() >= 3 && contains_phrase(query_l, &name_l) {
            return 85;
        }
        if query_l.len() >= 3 && contains_phrase(&name_l, query_l) {
            return 75;
        }
        let name_toks = word_tokens(&name_l);
        let query_toks = word_tokens(query_l);
        // Token-subset scoring requires >=3-char tokens: 1-2 char tokens
        // ("in", "on", "e") appear in virtually every sentence.
        let all_name_in_query =
            !name_toks.is_empty() && name_toks.iter().all(|t| t.len() >= 3 && query_toks.contains(t));
        if all_name_in_query {
            return 65;
        }
        let all_query_in_name =
            !query_toks.is_empty() && query_toks.iter().all(|t| t.len() >= 3 && name_toks.contains(t));
        if all_query_in_name {
            return 60;
        }
    }
    if let Some(sel) = el.selector.as_deref() {
        let sel_l = sel.trim().to_ascii_lowercase();
        if !sel_l.is_empty() && query_l.len() >= 3 && contains_phrase(&sel_l, query_l) {
            return 40;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(name: &str, role: &str, cx: i32) -> ObservedElement {
        ObservedElement {
            id: format!("el-{name}"),
            name: name.to_string(),
            role: role.to_string(),
            bounds: WindowRect { left: cx, top: 0, width: 80, height: 24 },
            center_x: cx + 40,
            center_y: 12,
            is_interactive: true,
            backend: PerceptionBackend::UiAutomation,
            selector: None,
            som_number: None,
        }
    }

    #[test]
    fn exact_name_beats_phrase_and_window_title_never_matches() {
        let settings_btn = el("Settings", "Button", 0);
        let window = el("App - settings.json", "Window", 500);
        assert_eq!(element_match_score("settings", &settings_btn), 100);
        assert_eq!(element_match_score("settings", &window), 0);
    }

    #[test]
    fn short_names_do_not_substring_match_sentences() {
        let e_in = el("In", "Button", 0);
        let e_e = el("e", "Text", 100);
        assert_eq!(element_match_score("open settings in the editor", &e_in), 0);
        assert_eq!(element_match_score("delete the file", &e_e), 0);
    }

    #[test]
    fn phrase_match_ranks_above_token_match() {
        let save_as = el("Save As", "Button", 0);
        let save = el("Save", "Button", 200);
        // "save as..." query: Save As is a phrase in query (85); Save also
        // phrase-matches (85) — both actionable, ranking handled by caller
        // tie logic. Token-only case:
        let save_file = el("Save File Now", "Button", 400);
        assert!(element_match_score("click save as", &save_as) >= 85);
        assert_eq!(element_match_score("save file now please", &save_file), 85);
        assert_eq!(element_match_score("unrelated button", &save), 0);
    }

    #[test]
    fn confidence_monotonic_in_score() {
        assert!(confidence_for_score(100) > confidence_for_score(85));
        assert!(confidence_for_score(85) > confidence_for_score(75));
        assert!(confidence_for_score(75) > confidence_for_score(65));
    }
}
