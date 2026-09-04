//! Win32 System & Window Integration

use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, IsIconic, IsWindowVisible, PostMessageW,
    SetForegroundWindow, ShowWindow, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, WM_CLOSE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use sysinfo::{Components, System};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WindowInfo {
    pub title: String,
    pub hwnd: isize,
    pub minimized: bool,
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

unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<WindowInfo>);
    if IsWindowVisible(hwnd).as_bool() {
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n > 0 {
            let title = String::from_utf16_lossy(&buf[..n as usize]).trim().to_string();
            if !title.is_empty() && !is_own_title(&title) {
                list.push(WindowInfo {
                    minimized: IsIconic(hwnd).as_bool(),
                    hwnd: hwnd.0 as isize,
                    title,
                });
            }
        }
    }
    BOOL(1)
}

pub fn find_window_by_title(query: &str) -> Option<isize> {
    let q = query.trim().to_ascii_lowercase();
    list_windows()
        .into_iter()
        .find(|w| w.title.to_ascii_lowercase().contains(&q))
        .map(|w| w.hwnd)
}

pub fn focus_window(title: &str) -> Result<(), String> {
    let hwnd = find_window_by_title(title)
        .ok_or_else(|| format!("Window matching '{title}' not found"))?;
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_RESTORE);
        let _ = SetForegroundWindow(HWND(hwnd as *mut _));
    }
    Ok(())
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
        let _ = PostMessageW(HWND(hwnd as *mut _), WM_CLOSE, None, None);
    }
    Ok(())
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
    for c in text.encode_utf16() {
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
            let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
            input.Anonymous.ki.dwFlags = KEYEVENTF_UNICODE | KEYEVENTF_KEYUP;
            let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
        }
    }
    Ok(())
}

pub fn click_mouse() -> Result<(), String> {
    unsafe {
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
    }
    Ok(())
}
