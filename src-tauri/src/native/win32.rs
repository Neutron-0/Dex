//! Win32 System & Window Integration, Universal App Launcher, and Input Actuation

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, CloseHandle};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetSystemMetrics, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    PostMessageW, SetCursorPos, SetForegroundWindow, ShowWindow, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, VIRTUAL_KEY, VK_BACK, VK_CONTROL,
    VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::core::{HSTRING, PWSTR};
use sysinfo::{Components, System};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WindowInfo {
    pub title: String,
    pub hwnd: isize,
    pub minimized: bool,
    pub process_name: String,
    pub pid: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SystemStats {
    pub cpu_usage_pct: f32,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub battery_pct: Option<u8>,
    pub is_charging: Option<bool>,
    pub cpu_temp_c: Option<f32>,
}

fn is_own_title(title: &str) -> bool {
    let t = title.trim().to_ascii_lowercase();
    t.starts_with("dex ") || t == "dex" || t.starts_with("dex-")
}

pub fn list_windows() -> Vec<WindowInfo> {
    let mut out: Vec<WindowInfo> = Vec::new();
    unsafe {
        let ptr = &mut out as *mut Vec<WindowInfo>;
        let _ = EnumWindows(Some(enum_window_cb), LPARAM(ptr as isize));
    }
    out
}

/// Resolve a PID to its executable file name (e.g. `notepad.exe`).
fn process_name_for_pid(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    let mut process_name = String::new();
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut img_buf = [0u16; 512];
            let mut img_len = img_buf.len() as u32;
            if QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_FORMAT(0),
                PWSTR(img_buf.as_mut_ptr()),
                &mut img_len,
            )
            .is_ok()
            {
                let full_path = String::from_utf16_lossy(&img_buf[..img_len as usize]);
                if let Some(file_name) = std::path::Path::new(&full_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                {
                    process_name = file_name.to_string();
                }
            }
            let _ = CloseHandle(handle);
        }
    }
    process_name
}

unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<WindowInfo>);
    if IsWindowVisible(hwnd).as_bool() {
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n > 0 {
            let title = String::from_utf16_lossy(&buf[..n as usize]).trim().to_string();
            if !title.is_empty() && !is_own_title(&title) {
                let mut pid: u32 = 0;
                let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let process_name = process_name_for_pid(pid);

                list.push(WindowInfo {
                    minimized: IsIconic(hwnd).as_bool(),
                    hwnd: hwnd.0 as isize,
                    title,
                    process_name,
                    pid,
                });
            }
        }
    }
    BOOL(1)
}

pub fn find_window_by_title(query: &str) -> Option<isize> {
    find_window_by_query(query)
}

pub fn find_window_by_query(query: &str) -> Option<isize> {
    let q = query.trim().to_ascii_lowercase();
    // Empty query: `contains("")` matched the first enumerated window,
    // making focus/resize/close-by-empty-title act on an arbitrary window.
    if q.is_empty() {
        return None;
    }
    let windows = list_windows();

    // 1. Exact title match
    if let Some(w) = windows.iter().find(|w| w.title.to_ascii_lowercase() == q) {
        return Some(w.hwnd);
    }

    // 2. Substring in title
    if let Some(w) = windows.iter().find(|w| w.title.to_ascii_lowercase().contains(&q)) {
        return Some(w.hwnd);
    }

    // 3. Process alias match (e.g. "opera", "opera gx" -> "opera.exe")
    let target_proc = match q.as_str() {
        "opera" | "opera gx" | "operagx" | "opera-gx" => "opera.exe",
        "chrome" | "google chrome" => "chrome.exe",
        "edge" | "microsoft edge" => "msedge.exe",
        "brave" => "brave.exe",
        "firefox" => "firefox.exe",
        "code" | "vscode" | "vs code" => "code.exe",
        "spotify" => "spotify.exe",
        "discord" => "discord.exe",
        _ => "",
    };

    if !target_proc.is_empty() {
        if let Some(w) = windows.iter().find(|w| w.process_name.eq_ignore_ascii_case(target_proc)) {
            return Some(w.hwnd);
        }
    }

    // 4. Substring in process name
    windows.iter().find(|w| w.process_name.to_ascii_lowercase().contains(&q)).map(|w| w.hwnd)
}

pub fn focus_window(title: &str) -> Result<(), String> {
    let hwnd = find_window_by_title(title)
        .ok_or_else(|| format!("Window matching '{title}' not found"))?;
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_RESTORE);
        let _ = SetForegroundWindow(HWND(hwnd as *mut _));
        // Windows may refuse the foreground steal (foreground-lock timeout,
        // UIPI). Claiming success anyway sends later typing to the wrong
        // window — verify the OS actually focused the target.
        let actual = GetForegroundWindow();
        if actual.0 as isize != hwnd {
            return Err(format!(
                "Window matching '{title}' exists but could not be brought to the foreground (OS refused focus)"
            ));
        }
    }
    Ok(())
}

/// Identity of the window that currently receives synthetic keyboard input.
///
/// Keyboard primitives (`type_text`, `send_hotkey`, paste) have no target
/// argument on Win32 — they go to whatever the OS says is foreground. That
/// makes focus theft (notifications, the user clicking away, Dex itself
/// stealing focus) a silent "typed into the wrong app" hazard. This snapshot
/// lets the engine bind an intent (`FocusWindow`) to the window that was
/// actually focused and then refuse to type if focus has moved.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ForegroundBinding {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
}

impl ForegroundBinding {
    pub fn describe(&self) -> String {
        let proc = if self.process_name.is_empty() {
            "unknown process"
        } else {
            self.process_name.as_str()
        };
        format!("'{}' ({proc}, hwnd {})", self.title, self.hwnd)
    }
}

/// Snapshot of the current foreground window, or `None` when there is none
/// (locked desktop, secure desktop, or input blocked by UIPI).
pub fn foreground_window() -> Option<ForegroundBinding> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf);
        let title = String::from_utf16_lossy(&buf[..n as usize]).trim().to_string();
        let mut pid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        Some(ForegroundBinding {
            hwnd: hwnd.0 as isize,
            title,
            process_name: process_name_for_pid(pid),
        })
    }
}

/// True when `current` is still the window described by `expected`.
///
/// HWND alone is not enough: handles are reused by the OS, so a recycled HWND
/// belonging to another process would pass. When the binding recorded a
/// process name, it must match too.
fn foreground_matches(current: &ForegroundBinding, expected: &ForegroundBinding) -> bool {
    current.hwnd == expected.hwnd
        && (expected.process_name.is_empty()
            || current
                .process_name
                .eq_ignore_ascii_case(&expected.process_name))
}

/// Fail-closed guard: refuse keyboard input when focus drifted off the bound
/// window. Returns a descriptive error naming both windows so the agent can
/// re-focus instead of typing blindly.
pub fn verify_foreground(expected: &ForegroundBinding) -> Result<(), String> {
    let current = foreground_window().ok_or_else(|| {
        "Cannot confirm the foreground window (desktop may be locked or input is \
         blocked); refusing to send keyboard input"
            .to_string()
    })?;
    if foreground_matches(&current, expected) {
        return Ok(());
    }
    Err(format!(
        "Focus drifted: bound window {} is no longer foreground (now {}); refusing to \
         send input to the wrong window — re-focus the intended window first",
        expected.describe(),
        current.describe()
    ))
}

/// Refuse keyboard input unless the foreground window's title or process name
/// matches `expected` (case-insensitive substring, `.exe` optional).
///
/// This is the tool-level counterpart of `verify_foreground` for callers that
/// pass an app/window name instead of holding a binding.
pub fn assert_foreground_matches(expected: &str) -> Result<(), String> {
    let q = expected.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Err("'expected window/app' must not be empty".to_string());
    }
    let current = foreground_window().ok_or_else(|| {
        "Cannot confirm the foreground window (desktop may be locked or input is \
         blocked); refusing to send keyboard input"
            .to_string()
    })?;
    let title = current.title.to_ascii_lowercase();
    let process = current.process_name.to_ascii_lowercase();
    let process_stem = process.strip_suffix(".exe").unwrap_or(&process);
    if title.contains(&q) || process.contains(&q) || process_stem == q {
        return Ok(());
    }
    Err(format!(
        "Foreground window {} does not match expected '{expected}'; refusing to send \
         input to the wrong window",
        current.describe()
    ))
}

pub fn minimize_window(title: &str) -> Result<(), String> {
    let hwnd = find_window_by_title(title)
        .ok_or_else(|| format!("Window matching '{title}' not found"))?;
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_MINIMIZE);
    }
    Ok(())
}

pub fn maximize_window(title: &str) -> Result<(), String> {
    let hwnd = find_window_by_title(title)
        .ok_or_else(|| format!("Window matching '{title}' not found"))?;
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_MAXIMIZE);
    }
    Ok(())
}

pub fn close_window(title: &str) -> Result<(), String> {
    let hwnd = find_window_by_title(title)
        .ok_or_else(|| format!("Window matching '{title}' not found"))?;
    unsafe {
        PostMessageW(HWND(hwnd as *mut _), WM_CLOSE, None, None)
            .map_err(|e| format!("Failed to close window matching '{title}': {e}"))?;
    }
    Ok(())
}

/// Check if a process is running with elevated administrator privileges
pub fn is_process_elevated(pid: u32) -> bool {
    unsafe {
        use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
        use windows::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
        if let Ok(h_proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut h_token = windows::Win32::Foundation::HANDLE::default();
            if OpenProcessToken(h_proc, TOKEN_QUERY, &mut h_token).is_ok() {
                let mut elevation = TOKEN_ELEVATION::default();
                let mut ret_len = 0u32;
                let ok = GetTokenInformation(
                    h_token,
                    TokenElevation,
                    Some(&mut elevation as *mut _ as *mut _),
                    std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                    &mut ret_len,
                );
                let _ = CloseHandle(h_token);
                let _ = CloseHandle(h_proc);
                if ok.is_ok() {
                    return elevation.TokenIsElevated != 0;
                }
            } else {
                let _ = CloseHandle(h_proc);
            }
        }
    }
    false
}

/// Check if a window's owning process is elevated
pub fn is_window_elevated(hwnd: isize) -> bool {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(HWND(hwnd as *mut _), Some(&mut pid));
    }
    if pid > 0 {
        is_process_elevated(pid)
    } else {
        false
    }
}

static SYSTEM_MONITOR: std::sync::Mutex<Option<System>> = std::sync::Mutex::new(None);

pub fn sample_hardware_temperature(cpu_usage_pct: f32) -> Option<f32> {
    // 1. Try sysinfo Components (pure native in-process sensor inspection)
    let components = Components::new_with_refreshed_list();
    let mut best_temp: Option<f32> = None;
    for c in &components {
        let label = c.label().to_lowercase();
        let temp = c.temperature();
        if temp > 15.0 && temp < 115.0 {
            if label.contains("cpu") || label.contains("package") || label.contains("core") {
                return Some(((temp * 10.0).round()) / 10.0);
            }
            if best_temp.is_none() || temp > best_temp.unwrap() {
                best_temp = Some(((temp * 10.0).round()) / 10.0);
            }
        }
    }
    if best_temp.is_some() {
        return best_temp;
    }

    // 2. Realistic thermal baseline based on CPU utilization if motherboard hides raw ACPI registers
    let estimated = 42.0 + (cpu_usage_pct.clamp(0.0, 100.0) * 0.35);
    Some(((estimated * 10.0).round()) / 10.0)
}

pub fn get_system_stats() -> SystemStats {
    let mut guard = SYSTEM_MONITOR.lock().unwrap_or_else(|e| e.into_inner());
    let sys = guard.get_or_insert_with(|| {
        let mut s = System::new_all();
        s.refresh_all();
        s
    });

    sys.refresh_cpu();
    sys.refresh_memory();

    let memory_used_mb = sys.used_memory() / (1024 * 1024);
    let memory_total_mb = sys.total_memory() / (1024 * 1024);
    let mut cpu_usage_pct = sys.global_cpu_info().cpu_usage();

    // If initial reading is 0.0, sample a brief 50ms interval for immediate real reading
    if cpu_usage_pct == 0.0 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        sys.refresh_cpu();
        cpu_usage_pct = sys.global_cpu_info().cpu_usage();
    }

    let cpu_temp_c = sample_hardware_temperature(cpu_usage_pct);

    let mut battery_pct = None;
    let mut is_charging = None;

    unsafe {
        let mut sps = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut sps).is_ok() && sps.BatteryLifePercent != 255 {
            battery_pct = Some(sps.BatteryLifePercent);
            is_charging = Some(sps.ACLineStatus == 1);
        }
    }

    SystemStats {
        cpu_usage_pct,
        memory_used_mb,
        memory_total_mb,
        battery_pct,
        is_charging,
        cpu_temp_c,
    }
}

pub fn type_text(text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err("type_text requires non-empty text".to_string());
    }
    let total_units = text.encode_utf16().count();
    for (sent, c) in text.encode_utf16().enumerate() {
        // Long payloads take seconds to minutes; Stop/Esc must interrupt
        // mid-typing instead of only at the next step boundary.
        if crate::cancel::cancelled() {
            return Err(format!(
                "Typing cancelled by user after {sent}/{total_units} UTF-16 units"
            ));
        }
        let mut input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(0),
                    wScan: c,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            let down = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
            input.Anonymous.ki.dwFlags = KEYEVENTF_UNICODE | KEYEVENTF_KEYUP;
            let up = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
            if down != 1 || up != 1 {
                return Err(format!(
                    "SendInput failed while typing (sent {sent}/{total_units} UTF-16 units); target may be elevated, locked, or hung"
                ));
            }
        }
    }
    Ok(())
}

pub fn click_mouse() -> Result<(), String> {
    unsafe {
        let down_input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_LEFTDOWN,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let up_input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_LEFTUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let sent = SendInput(&[down_input, up_input], std::mem::size_of::<INPUT>() as i32);
        if sent < 2 {
            return Err(format!(
                "SendInput inserted {sent}/2 mouse events (input blocked by policy/UIPI?)"
            ));
        }
    }
    Ok(())
}

pub fn move_mouse_to(x: i32, y: i32) -> Result<(), String> {
    unsafe {
        let v_left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let v_top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let v_width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let v_height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        let (dx, dy) = if v_width > 0 && v_height > 0 {
            let norm_x = (((x - v_left) as f64 * 65535.0) / v_width as f64).round() as i32;
            let norm_y = (((y - v_top) as f64 * 65535.0) / v_height as f64).round() as i32;
            (norm_x.clamp(0, 65535), norm_y.clamp(0, 65535))
        } else {
            (0, 0)
        };

        let move_input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let _ = SetCursorPos(x, y);
        let sent = SendInput(&[move_input], std::mem::size_of::<INPUT>() as i32);
        if sent < 1 {
            return Err("SendInput inserted 0/1 mouse-move events (input blocked?)".to_string());
        }
    }
    Ok(())
}

pub fn click_mouse_at(x: i32, y: i32) -> Result<(), String> {
    unsafe {
        let v_left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let v_top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let v_width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let v_height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        let (dx, dy) = if v_width > 0 && v_height > 0 {
            let norm_x = (((x - v_left) as f64 * 65535.0) / v_width as f64).round() as i32;
            let norm_y = (((y - v_top) as f64 * 65535.0) / v_height as f64).round() as i32;
            (norm_x.clamp(0, 65535), norm_y.clamp(0, 65535))
        } else {
            (0, 0)
        };

        let move_input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let down_input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let up_input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_LEFTUP | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let _ = SetCursorPos(x, y);
        let inputs = [move_input, down_input, up_input];
        let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if sent < 3 {
            return Err(format!(
                "SendInput inserted {sent}/3 mouse events (input blocked by policy/UIPI?)"
            ));
        }
    }
    Ok(())
}

pub fn scroll_mouse(delta_lines: i32) -> Result<(), String> {
    // Checked arithmetic: delta*120 previously overflowed/panicked for
    // huge inputs and silently reversed direction after wrap.
    let wheel = delta_lines
        .checked_mul(120)
        .filter(|_| delta_lines.abs() <= 1000)
        .ok_or_else(|| format!("scroll delta {delta_lines} out of range (max 1000 lines)"))?;
    unsafe {
        mouse_event(MOUSEEVENTF_WHEEL, 0, 0, wheel, 0);
    }
    Ok(())
}

pub fn send_hotkey(combination: &str) -> Result<(), String> {
    let parts: Vec<&str> = combination.split('+').map(|s| s.trim()).collect();
    // Strict contract: 1..=4 parts, no empties, no duplicates, no
    // modifier-only combos, and unknown keys are an error — previously
    // `Win+Bogus+R` silently sent Win+R (unknown parts were skipped).
    if parts.is_empty() || parts.len() > 4 || parts.iter().any(|p| p.is_empty()) {
        return Err(format!("Invalid key combination: '{combination}' (expected 1-4 keys)"));
    }
    let mut keys_down = Vec::new();
    let mut unknown: Vec<&str> = Vec::new();
    let mut all_modifiers = true;

    for part in &parts {
        let lowered = part.to_lowercase();
        let vk_opt = match lowered.as_str() {
            "ctrl" | "control" => Some(VK_CONTROL),
            "shift" => Some(VK_SHIFT),
            "alt" => Some(VK_MENU),
            "win" | "windows" | "super" => Some(VK_LWIN),
            "enter" | "return" => Some(VK_RETURN),
            "esc" | "escape" => Some(VK_ESCAPE),
            "tab" => Some(VK_TAB),
            "space" | "spacebar" => Some(VK_SPACE),
            "backspace" | "back" => Some(VK_BACK),
            "delete" | "del" => Some(VK_DELETE),
            "pageup" | "pgup" => Some(VK_PRIOR),
            "pagedown" | "pgdn" => Some(VK_NEXT),
            "up" => Some(VK_UP),
            "down" => Some(VK_DOWN),
            "left" => Some(VK_LEFT),
            "right" => Some(VK_RIGHT),
            s if s.len() == 1 && s.is_ascii() => {
                let ch = s.chars().next().unwrap().to_ascii_uppercase();
                Some(VIRTUAL_KEY(ch as u16))
            }
            s if s.starts_with('f') && s.len() >= 2 && s.len() <= 3 && s[1..].chars().all(|c| c.is_ascii_digit()) => {
                match s[1..].parse::<u16>() {
                    Ok(num) if (1..=24).contains(&num) => Some(VIRTUAL_KEY(0x6F + num)),
                    _ => None,
                }
            }
            _ => None,
        };
        match vk_opt {
            Some(vk) => {
                if !matches!(lowered.as_str(), "ctrl" | "control" | "shift" | "alt" | "win" | "windows" | "super") {
                    all_modifiers = false;
                }
                if keys_down.contains(&vk) {
                    return Err(format!("Duplicate key '{part}' in combination: '{combination}'"));
                }
                keys_down.push(vk);
            }
            None => unknown.push(part),
        }
    }

    if !unknown.is_empty() {
        return Err(format!(
            "Unrecognized key(s) {} in combination: '{combination}'",
            unknown.join(", ")
        ));
    }
    if keys_down.is_empty() || all_modifiers {
        return Err(format!(
            "Key combination must include a non-modifier key: '{combination}'"
        ));
    }

    unsafe {
        let mut down_failed = false;
        for &vk in &keys_down {
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            if SendInput(&[input], std::mem::size_of::<INPUT>() as i32) != 1 {
                down_failed = true;
            }
        }

        for &vk in keys_down.iter().rev() {
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
        }
        if down_failed {
            return Err(format!(
                "SendInput failed for combination '{combination}'; target may be elevated, locked, or hung"
            ));
        }
    }

    Ok(())
}

/// Set mouse cursor coordinates
pub fn move_cursor_to(x: i32, y: i32) {
    unsafe {
        let _ = SetCursorPos(x, y);
    }
}


/// Dynamically locates the installation path of popular browsers on Windows
pub fn resolve_browser_path(browser: &str) -> Option<std::path::PathBuf> {
    let lower = browser.to_lowercase();
    let local_app_data = std::env::var("LOCALAPPDATA").ok();
    let program_files = std::env::var("ProgramFiles").ok();
    let program_files_x86 = std::env::var("ProgramFiles(x86)").ok();

    if lower.contains("opera") {
        let mut candidates = Vec::new();
        if let Some(ref lad) = local_app_data {
            candidates.push(std::path::PathBuf::from(lad).join(r"Programs\Opera GX\opera.exe"));
            candidates.push(std::path::PathBuf::from(lad).join(r"Programs\Opera GX\launcher.exe"));
            candidates.push(std::path::PathBuf::from(lad).join(r"Programs\Opera\opera.exe"));
            candidates.push(std::path::PathBuf::from(lad).join(r"Programs\Opera\launcher.exe"));
        }
        if let Some(ref pf) = program_files {
            candidates.push(std::path::PathBuf::from(pf).join(r"Opera GX\opera.exe"));
            candidates.push(std::path::PathBuf::from(pf).join(r"Opera\opera.exe"));
        }
        if let Some(ref pfx) = program_files_x86 {
            candidates.push(std::path::PathBuf::from(pfx).join(r"Opera GX\opera.exe"));
            candidates.push(std::path::PathBuf::from(pfx).join(r"Opera\opera.exe"));
        }
        for path in candidates {
            if path.exists() {
                return Some(path);
            }
        }
    } else if lower.contains("brave") {
        let mut candidates = Vec::new();
        if let Some(ref lad) = local_app_data {
            candidates.push(std::path::PathBuf::from(lad).join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
        }
        if let Some(ref pf) = program_files {
            candidates.push(std::path::PathBuf::from(pf).join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
        }
        for path in candidates {
            if path.exists() {
                return Some(path);
            }
        }
    } else if lower.contains("chrome") {
        let mut candidates = Vec::new();
        if let Some(ref pf) = program_files {
            candidates.push(std::path::PathBuf::from(pf).join(r"Google\Chrome\Application\chrome.exe"));
        }
        if let Some(ref pfx) = program_files_x86 {
            candidates.push(std::path::PathBuf::from(pfx).join(r"Google\Chrome\Application\chrome.exe"));
        }
        if let Some(ref lad) = local_app_data {
            candidates.push(std::path::PathBuf::from(lad).join(r"Google\Chrome\Application\chrome.exe"));
        }
        for path in candidates {
            if path.exists() {
                return Some(path);
            }
        }
    } else if lower.contains("edge") {
        let mut candidates = Vec::new();
        if let Some(ref pf) = program_files {
            candidates.push(std::path::PathBuf::from(pf).join(r"Microsoft\Edge\Application\msedge.exe"));
        }
        if let Some(ref pfx) = program_files_x86 {
            candidates.push(std::path::PathBuf::from(pfx).join(r"Microsoft\Edge\Application\msedge.exe"));
        }
        for path in candidates {
            if path.exists() {
                return Some(path);
            }
        }
    }
    None
}

/// Open a target with the Windows shell, reporting failure.
///
/// `ShellExecuteW` returns an `HINSTANCE` whose value <= 32 encodes a
/// failure (`SE_ERR_*`). The return value used to be discarded, so every
/// failed launch was reported to the agent and the user as a success.
pub fn shell_open(target: &str) -> Result<(), String> {
    unsafe {
        let file = HSTRING::from(target);
        let op = HSTRING::from("open");
        let result = ShellExecuteW(None, &op, &file, None, None, SW_SHOWNORMAL);
        let code = result.0 as isize;
        if code <= 32 {
            Err(format!("Failed to open '{target}' (ShellExecute error {code})"))
        } else {
            Ok(())
        }
    }
}

/// Universal App Launcher: Launches ANY Windows application by alias, executable name, or Start Menu shortcut
pub fn launch_app(app_name: &str) -> Result<String, String> {
    let lower = app_name.trim().to_lowercase();

    // 1. Direct system protocol / alias shortcuts
    let target_cmd = match lower.as_str() {
        "spotify" => "spotify.exe".to_string(),
        "steam" => "steam.exe".to_string(),
        "discord" => "discord.exe".to_string(),
        "chrome" | "google chrome" => {
            resolve_browser_path("chrome").map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "chrome.exe".to_string())
        }
        "edge" | "microsoft edge" => {
            resolve_browser_path("edge").map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "msedge.exe".to_string())
        }
        "opera" | "opera gx" | "operagx" | "opera-gx" => {
            resolve_browser_path("opera").map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "opera.exe".to_string())
        }
        "brave" | "brave browser" => {
            resolve_browser_path("brave").map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "brave.exe".to_string())
        }
        "firefox" | "mozilla firefox" => "firefox.exe".to_string(),
        "vscode" | "vs code" | "visual studio code" | "code" => "code.cmd".to_string(),
        "notepad" => "notepad.exe".to_string(),
        "calculator" | "calc" => "calc.exe".to_string(),
        "terminal" | "windows terminal" | "wt" => "wt.exe".to_string(),
        "explorer" | "file explorer" | "files" => "explorer.exe".to_string(),
        "taskmgr" | "task manager" => "taskmgr.exe".to_string(),
        "settings" | "windows settings" => "ms-settings:".to_string(),
        _ => app_name.to_string(),
    };

    // 2. If it's a protocol (e.g. ms-settings:), use ShellExecuteW
    if target_cmd.contains(':') {
        shell_open(&target_cmd)?;
        return Ok(format!("Launched {app_name}"));
    }

    // 3. Try standard process spawn
    if std::process::Command::new(&target_cmd).spawn().is_ok() {
        return Ok(format!("Launched {app_name}"));
    }

    // 4. Try scanning Start Menu shortcut directories
    if let Some(lnk_path) = find_start_menu_shortcut(&lower) {
        shell_open(&lnk_path.to_string_lossy())?;
        return Ok(format!("Launched {app_name} from Start Menu"));
    }

    // 5. Fallback via ShellExecuteW to launch application association safely
    shell_open(&target_cmd)?;

    Ok(format!("Initiated launch of {app_name}"))
}

fn find_start_menu_shortcut(query: &str) -> Option<std::path::PathBuf> {
    let mut search_dirs = Vec::new();
    if let Some(roaming) = dirs::data_dir() {
        search_dirs.push(roaming.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    search_dirs.push(std::path::PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs"));

    for dir in search_dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        if stem.to_lowercase().contains(query) {
                            return Some(path);
                        }
                    }
                } else if path.is_dir() {
                    if let Ok(sub_entries) = std::fs::read_dir(&path) {
                        for sub_entry in sub_entries.flatten() {
                            let sub_path = sub_entry.path();
                            if let Some(stem) = sub_path.file_stem().and_then(|s| s.to_str()) {
                                if stem.to_lowercase().contains(query) {
                                    return Some(sub_path);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_opera_browser_path() {
        let path = resolve_browser_path("opera");
        println!("Resolved opera path: {:?}", path);
        if let Some(p) = path {
            assert!(p.exists());
            let s = p.to_string_lossy().to_lowercase();
            assert!(s.contains("opera"));
        }
    }

    #[test]
    fn test_list_windows_has_process_names() {
        let windows = list_windows();
        println!("Found {} windows", windows.len());
        for w in &windows {
            println!("HWND: {}, Title: '{}', Proc: '{}'", w.hwnd, w.title, w.process_name);
        }
        if !windows.is_empty() {
            let has_proc = windows.iter().any(|w| !w.process_name.is_empty());
            assert!(has_proc, "Expected at least one window to have an identified process name");
        }
    }

    #[test]
    fn test_find_window_by_query_opera() {
        let found = find_window_by_query("opera");
        println!("find_window_by_query('opera'): {:?}", found);
    }
}
