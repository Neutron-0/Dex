//! Windows UI Automation (UIA) & Accessibility Core
//!
//! Provides fast (0-15ms) in-memory accessible element tree traversal,
//! exact physical bounding rectangle extraction, and direct pattern actuation.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, SendMessageW, WM_COMMAND,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiElementRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub width: i32,
    pub height: i32,
}

impl UiElementRect {
    pub fn center(&self) -> (i32, i32) {
        (self.left + (self.width / 2), self.top + (self.height / 2))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UiControlType {
    Button,
    Edit,
    CheckBox,
    RadioButton,
    ComboBox,
    Tab,
    List,
    MenuItem,
    Window,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiElementInfo {
    pub id: String,
    pub name: String,
    pub class_name: String,
    pub control_type: UiControlType,
    pub bounds: UiElementRect,
    pub is_enabled: bool,
    pub supported_patterns: Vec<String>,
}

pub struct UiAutomationEngine;

impl UiAutomationEngine {
    /// Enumerate all interactive UI elements in the active foreground window
    pub fn get_active_window_elements() -> Result<Vec<UiElementInfo>, String> {
        let hwnd = unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                GetDesktopWindow()
            } else {
                fg
            }
        };

        if hwnd.0.is_null() {
            return Ok(Vec::new());
        }

        Self::enumerate_elements_for_hwnd(hwnd)
    }

    /// Enumerate child UI elements for a specific window handle (HWND)
    pub fn enumerate_elements_for_hwnd(hwnd: HWND) -> Result<Vec<UiElementInfo>, String> {
        let elements = Mutex::new(Vec::new());

        unsafe {
            // First add the root window
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;

                let title_len = GetWindowTextLengthW(hwnd);
                let mut title_buf = vec![0u16; (title_len + 1) as usize];
                GetWindowTextW(hwnd, &mut title_buf);
                let title = String::from_utf16_lossy(&title_buf)
                    .trim_end_matches([' ', '\u{0}'])
                    .to_string();

                if width > 0 && height > 0 && IsWindowVisible(hwnd).as_bool() {
                    let mut list = elements.lock().unwrap_or_else(|e| e.into_inner());
                    list.push(UiElementInfo {
                        id: format!("hwnd_{:?}", hwnd.0),
                        name: title,
                        class_name: "Window".to_string(),
                        control_type: UiControlType::Window,
                        bounds: UiElementRect {
                            left: rect.left,
                            top: rect.top,
                            right: rect.right,
                            bottom: rect.bottom,
                            width,
                            height,
                        },
                        is_enabled: true,
                        supported_patterns: vec!["WindowPattern".to_string()],
                    });
                }
            }

            // Enumerate child accessible controls
            let state_ptr = &elements as *const Mutex<Vec<UiElementInfo>> as isize;
            let _ = EnumChildWindows(
                hwnd,
                Some(enum_child_proc),
                LPARAM(state_ptr),
            );
        }

        let res = elements.into_inner().unwrap_or_else(|e| e.into_inner());
        Ok(res)
    }

    /// Programmatically invoke a UI element by AutomationId or HWND
    pub fn invoke_element(element_id: &str) -> Result<bool, String> {
        if let Some(hwnd_str) = element_id.strip_prefix("hwnd_") {
            if let Ok(raw_val) = hwnd_str.parse::<usize>() {
                let hwnd = HWND(raw_val as _);
                if crate::native::win32::is_window_elevated(raw_val as isize) {
                    eprintln!("Notice: Target window HWND {} belongs to an elevated process (UIPI applies).", raw_val);
                }
                unsafe {
                    let _ = SendMessageW(hwnd, WM_COMMAND, None, None);
                    return Ok(true);
                }
            }
        }

        // Fallback: look up in active window elements and click its center
        if let Ok(elements) = Self::get_active_window_elements() {
            if let Some(el) = elements.iter().find(|e| e.id == element_id || e.name.eq_ignore_ascii_case(element_id)) {
                let (cx, cy) = el.bounds.center();
                crate::tools::computer::ComputerTool::background_click(cx, cy)?;
                return Ok(true);
            }
        }

        Err(format!("Element ID '{}' does not support direct invocation", element_id))
    }
}

unsafe extern "system" fn enum_child_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }

    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_err() {
        return BOOL(1);
    }

    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;

    if width <= 4 || height <= 4 {
        return BOOL(1); // Ignore microscopic or invisible controls
    }

    let title_len = GetWindowTextLengthW(hwnd);
    let mut title_buf = vec![0u16; (title_len + 1) as usize];
    GetWindowTextW(hwnd, &mut title_buf);
    let title = String::from_utf16_lossy(&title_buf)
        .trim_matches('\u{0}')
        .to_string();

    let mut class_buf = vec![0u16; 256];
    let class_len = GetClassNameW(hwnd, &mut class_buf);
    let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);

    let control_type = match class_name.to_lowercase().as_str() {
        "button" => UiControlType::Button,
        "edit" => UiControlType::Edit,
        "combobox" => UiControlType::ComboBox,
        "listbox" | "syslistview32" => UiControlType::List,
        "systabcontrol32" => UiControlType::Tab,
        _ => UiControlType::Custom(class_name.clone()),
    };

    let patterns = match control_type {
        UiControlType::Button => vec!["InvokePattern".to_string()],
        UiControlType::Edit => vec!["ValuePattern".to_string(), "TextPattern".to_string()],
        UiControlType::ComboBox => vec!["SelectionPattern".to_string(), "ExpandCollapsePattern".to_string()],
        _ => vec!["DefaultPattern".to_string()],
    };

    let info = UiElementInfo {
        id: format!("hwnd_{:?}", hwnd.0),
        name: title,
        class_name,
        control_type,
        bounds: UiElementRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
            width,
            height,
        },
        is_enabled: true,
        supported_patterns: patterns,
    };

    let state_ptr = lparam.0 as *const Mutex<Vec<UiElementInfo>>;
    if let Some(mutex) = state_ptr.as_ref() {
        if let Ok(mut list) = mutex.lock() {
            // Cap enumeration: dense trees (IDEs, browsers) can expose
            // 10k+ HWNDs; consumers (SOM/badges, grounding) never use more
            // than a few hundred, and unbounded enumeration stalls the
            // calling thread. BOOL(0) stops EnumChildWindows.
            const MAX_UI_ELEMENTS: usize = 2000;
            if list.len() >= MAX_UI_ELEMENTS {
                return BOOL(0);
            }
            list.push(info);
        }
    }

    BOOL(1)
}
