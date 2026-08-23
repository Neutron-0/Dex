//! Win32 system control — the "Dex can do things on Windows" layer.
//!
//! Everything here talks to the Windows API directly (via the `windows`
//! crate): enumerate/focus/minimize/close windows, launch apps and open
//! files/URLs, control the master volume, and simulate keyboard/mouse input.
//!
//! These are called from the command engine (`command.rs`) on behalf of both
//! typed chat commands and spoken voice commands. Every function is fallible
//! and returns a human-readable error so the pet can explain what went wrong.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, VIRTUAL_KEY,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
    SetCursorPos, SetForegroundWindow, ShowWindow, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, WM_CLOSE,
};
use sysinfo::{Pid, System};

/// Windows that belong to Dex itself — never targets for window operations.
fn is_own_title(title: &str) -> bool {
    let t = title.trim().to_ascii_lowercase();
    t.starts_with("dex ") || t == "dex" || t.starts_with("dex-")
}

/// One visible top-level window on the desktop.
#[derive(Debug, Clone, Default)]
pub struct WindowInfo {
    pub title: String,
    pub hwnd: isize,
    pub minimized: bool,
}

/// Enumerate every visible top-level window (excluding Dex's own windows).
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
            let title = String::from_utf16_lossy(&buf[..n as usize])
                .trim()
                .to_string();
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

/// Find the first visible window whose title contains `query` (case-insensitive).
pub fn find_window_by_title(query: &str) -> Option<isize> {
    let q = query.trim().to_ascii_lowercase();
    list_windows()
        .into_iter()
        .find(|w| w.title.to_ascii_lowercase().contains(&q))
        .map(|w| w.hwnd)
}

/// The Dex chat/settings/menu window titles (excluded from window ops).
const SELF_TITLES: [&str; 4] = ["Dex Pet", "Dex Chat", "Dex Settings", "Dex Menu"];

fn apply_window_op(
    title: &str,
    cmd: windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD,
) -> Result<(), String> {
    let hwnd = find_window_by_title(title)
        .ok_or_else(|| format!("Couldn't find a window named “{title}”"))?;
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), cmd);
    }
    Ok(())
}

/// Gracefully close the window whose title contains `query` (WM_CLOSE).
pub fn close_window(query: &str) -> Result<(), String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("close what? say e.g. “close notepad”".to_string());
    }
    let hwnd =
        find_window_by_title(q).ok_or_else(|| format!("Couldn't find a window named “{q}”"))?;
    unsafe {
        PostMessageW(HWND(hwnd as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0))
            .map_err(|e| format!("close failed: {e}"))?;
    }
    Ok(())
}

pub fn minimize_window(query: &str) -> Result<(), String> {
    apply_window_op(query, SW_MINIMIZE)
}

pub fn maximize_window(query: &str) -> Result<(), String> {
    apply_window_op(query, SW_MAXIMIZE)
}

pub fn restore_window(query: &str) -> Result<(), String> {
    apply_window_op(query, SW_RESTORE)
}

/// Bring a window to the foreground (restoring it first if minimized).
pub fn focus_window(query: &str) -> Result<(), String> {
    let hwnd = find_window_by_title(query)
        .ok_or_else(|| format!("Couldn't find a window named “{query}”"))?;
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        // Attach our input queue so the foreground lock doesn't block us.
        let mut pid = 0u32;
        let other_thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let my_thread = GetCurrentThreadId();
        let _ = AttachThreadInput(my_thread, other_thread, true);
        let _ = SetForegroundWindow(hwnd);
        let _ = AttachThreadInput(my_thread, other_thread, false);
    }
    Ok(())
}

/// Human-readable one-line list of open windows (for “what's open?”).
pub fn window_summary() -> String {
    let mut titles: Vec<String> = list_windows()
        .into_iter()
        .filter(|w| !SELF_TITLES.iter().any(|s| w.title == *s))
        .map(|w| {
            if w.minimized {
                format!("{} (minimized)", w.title)
            } else {
                w.title
            }
        })
        .collect();
    titles.sort();
    titles.dedup();
    if titles.is_empty() {
        "no visible windows".to_string()
    } else {
        titles.join(", ")
    }
}

// ─────────────────────────── launch & tasks ───────────────────────────

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Open an app, file, folder, or URL with the default handler ("open" verb).
pub fn open(target: &str) -> Result<(), String> {
    let t = target.trim();
    if t.is_empty() {
        return Err("open what? say e.g. “open calculator”".to_string());
    }
    let file = wide(t);
    unsafe {
        let h = ShellExecuteW(
            None,
            None,
            PCWSTR(file.as_ptr()),
            None,
            None,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        if h.0 as isize <= 32 {
            return Err(format!("couldn't open “{t}” (error {})", h.0 as isize));
        }
    }
    Ok(())
}

// ─────────────────────────── volume (Core Audio) ───────────────────────────

/// Initialize COM for this thread (idempotent-safe). Errors other than
/// "already initialized with a different mode" are tolerated silently.
fn with_com<T>(f: impl FnOnce() -> windows::core::Result<T>) -> Result<T, String> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = f().map_err(|e| e.to_string());
        // Balance only a fresh S_OK (0); S_FALSE (1) means another init
        // already owns the thread, RPC_E_CHANGED_MODE means we must not uninit.
        if hr.0 == 0 {
            CoUninitialize();
        }
        r
    }
}

/// System-wide master volume endpoint (rendering device, multimedia role).
///
/// Uses `IAudioEndpointVolume` (NOT `ISimpleAudioVolume`) — the latter is
/// session-scoped and would only change Dex's own (silent) audio, not the
/// volume the user actually hears.
fn endpoint_volume() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(
            &windows::Win32::Media::Audio::MMDeviceEnumerator,
            None,
            CLSCTX_ALL,
        )?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }
}

/// Set system master volume, `level` in 0.0..=1.0.
pub fn volume_set(level: f32) -> Result<(), String> {
    let level = level.clamp(0.0, 1.0);
    with_com(|| unsafe { endpoint_volume()?.SetMasterVolumeLevelScalar(level, std::ptr::null()) })
}

pub fn volume_mute(muted: bool) -> Result<(), String> {
    with_com(|| unsafe { endpoint_volume()?.SetMute(BOOL(muted as i32), std::ptr::null()) })
}

pub fn volume_get() -> Result<f32, String> {
    with_com(|| unsafe { endpoint_volume()?.GetMasterVolumeLevelScalar() })
}

/// Nudge volume by a delta (-0.2 = "volume down a bit").
pub fn volume_step(delta: f32) -> Result<(), String> {
    let current = volume_get()?;
    volume_set(current + delta)
}

// ─────────────────────────── input simulation ───────────────────────────

/// Type text into the focused window (unicode-safe via SendInput).
pub fn type_text(text: &str) -> Result<(), String> {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2);
    // encode_utf16 → one keystroke pair per UTF-16 code unit, so surrogate
    // pairs (emoji, rare CJK) survive instead of being truncated to u16.
    for unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    if inputs.is_empty() {
        return Err("nothing to type".to_string());
    }
    unsafe {
        let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if sent as usize != inputs.len() {
            return Err("typing was interrupted".to_string());
        }
    }
    Ok(())
}

/// Left-click at screen coordinates (physical pixels).
pub fn mouse_click(x: i32, y: i32) -> Result<(), String> {
    unsafe {
        SetCursorPos(x, y).map_err(|e| e.to_string())?;
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
    }
    Ok(())
}

/// Current cursor position in physical pixels.
pub fn cursor_pos() -> Result<(i32, i32), String> {
    let mut pt = windows::Win32::Foundation::POINT::default();
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt)
            .map_err(|e| e.to_string())?;
    }
    Ok((pt.x, pt.y))
}

/// Left-click wherever the cursor currently is.
pub fn mouse_click_at_cursor() -> Result<(), String> {
    let (x, y) = cursor_pos()?;
    mouse_click(x, y)
}

// ─────────────────────────── time & date ───────────────────────────

/// "3:42 PM" style local time (no external crates needed).
pub fn time_now() -> String {
    let st: SYSTEMTIME = unsafe { GetLocalTime() };
    let mut h = st.wHour % 12;
    if h == 0 {
        h = 12;
    }
    let ampm = if st.wHour < 12 { "AM" } else { "PM" };
    format!("{h}:{:02} {ampm}", st.wMinute)
}

/// "August 11, 2026" style local date.
pub fn date_now() -> String {
    let st: SYSTEMTIME = unsafe { GetLocalTime() };
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let month = MONTHS
        .get((st.wMonth as usize).saturating_sub(1))
        .copied()
        .unwrap_or("?");
    format!("{month} {}, {}", st.wDay, st.wYear)
}

/// Comprehensive system status for LLM context and tool calls.
pub fn get_system_info() -> String {
    let t = time_now();
    let d = date_now();
    let vol = volume_get()
        .map(|v| format!("{:.0}%", v * 100.0))
        .unwrap_or_else(|_| "unknown".to_string());
    let wins = window_summary();
    format!("Time: {t} | Date: {d} | Master Volume: {vol} | Visible Windows: {wins}")
}

/// Structured battery statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryStats {
    pub percentage: u8,
    pub is_charging: bool,
}

/// Query battery stats as structured data for proactive alerts.
pub fn get_battery_stats_opt() -> Option<BatteryStats> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() && status.BatteryLifePercent <= 100 {
            Some(BatteryStats {
                percentage: status.BatteryLifePercent,
                is_charging: status.ACLineStatus == 1,
            })
        } else {
            None
        }
    }
}

/// Query battery status (percentage, AC connected).
pub fn get_battery_info() -> String {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            let ac = match status.ACLineStatus {
                0 => "On Battery",
                1 => "Plugged in (charging)",
                _ => "Unknown AC status",
            };
            let pct = if status.BatteryLifePercent <= 100 {
                format!("{}%", status.BatteryLifePercent)
            } else {
                "Unknown %".to_string()
            };
            format!("Battery: {pct} ({ac})")
        } else {
            "Battery status unavailable".to_string()
        }
    }
}

/// Retrieve CPU, RAM, and uptime system metrics.
pub fn get_system_stats() -> String {
    let mut sys = System::new_all();
    sys.refresh_all();
    let total_mem = sys.total_memory() / (1024 * 1024);
    let used_mem = sys.used_memory() / (1024 * 1024);
    let mem_pct = if total_mem > 0 { (used_mem as f64 / total_mem as f64 * 100.0) as u32 } else { 0 };
    let cpu_count = sys.cpus().len();
    let global_cpu = sys.global_cpu_info().cpu_usage();
    let uptime_hours = System::uptime() / 3600;
    let battery = get_battery_info();

    format!(
        "CPU: {:.1}% ({} cores) | RAM: {} MB / {} MB ({}%) | Uptime: {} hrs | {}",
        global_cpu, cpu_count, used_mem, total_mem, mem_pct, uptime_hours, battery
    )
}

/// List top processes sorted by CPU or Memory.
pub fn list_processes(sort_by: &str) -> String {
    let mut sys = System::new();
    sys.refresh_processes();

    let mut procs: Vec<_> = sys.processes().values().collect();
    if sort_by.eq_ignore_ascii_case("cpu") {
        procs.sort_by(|a, b| b.cpu_usage().partial_cmp(&a.cpu_usage()).unwrap_or(std::cmp::Ordering::Equal));
    } else {
        procs.sort_by(|a, b| b.memory().cmp(&a.memory()));
    }

    let top: Vec<String> = procs
        .into_iter()
        .take(10)
        .map(|p| {
            let mb = p.memory() / (1024 * 1024);
            format!("{} (PID: {}, RAM: {} MB, CPU: {:.1}%)", p.name(), p.pid(), mb, p.cpu_usage())
        })
        .collect();

    if top.is_empty() {
        "No active processes found".to_string()
    } else {
        top.join("\n")
    }
}

/// Terminate a process by name or PID.
pub fn kill_process(name_or_pid: &str) -> Result<String, String> {
    let target = name_or_pid.trim();
    if target.is_empty() {
        return Err("Process name or PID cannot be empty".to_string());
    }

    let mut sys = System::new();
    sys.refresh_processes();

    if let Ok(pid_num) = target.parse::<usize>() {
        let pid = Pid::from(pid_num);
        if let Some(p) = sys.process(pid) {
            let proc_name = p.name().to_string();
            if p.kill() {
                return Ok(format!("Terminated process '{}' (PID: {})", proc_name, pid));
            } else {
                return Err(format!("Failed to kill process (PID: {})", pid));
            }
        }
    }

    let mut killed = 0;
    for (_pid, p) in sys.processes() {
        let p_name = p.name();
        if p_name.eq_ignore_ascii_case(target) || p_name.to_lowercase().starts_with(&target.to_lowercase()) {
            if p.kill() {
                killed += 1;
            }
        }
    }

    if killed > 0 {
        Ok(format!("Terminated {} instance(s) of '{}'", killed, target))
    } else {
        Err(format!("No matching process found for '{}'", target))
    }
}

/// Execute a system action by name with JSON arguments (for LLM tool calling).
pub fn execute_action(name: &str, args: &serde_json::Value) -> Result<String, String> {
    match name {
        "list_windows" => Ok(window_summary()),
        "focus_window" => {
            let title = args["title"].as_str().unwrap_or("");
            focus_window(title).map(|_| format!("Focused window matching '{title}'"))
        }
        "minimize_window" => {
            let title = args["title"].as_str().unwrap_or("");
            minimize_window(title).map(|_| format!("Minimized window matching '{title}'"))
        }
        "maximize_window" => {
            let title = args["title"].as_str().unwrap_or("");
            maximize_window(title).map(|_| format!("Maximized window matching '{title}'"))
        }
        "restore_window" => {
            let title = args["title"].as_str().unwrap_or("");
            restore_window(title).map(|_| format!("Restored window matching '{title}'"))
        }
        "close_window" => {
            let title = args["title"].as_str().unwrap_or("");
            close_window(title).map(|_| format!("Closed window matching '{title}'"))
        }
        "set_volume" => {
            let lvl = args["level"]
                .as_f64()
                .or_else(|| args["level"].as_str().and_then(|s| s.parse().ok()))
                .unwrap_or(50.0);
            let scalar = (lvl / 100.0).clamp(0.0, 1.0) as f32;
            volume_set(scalar).map(|_| format!("Set master volume to {:.0}%", scalar * 100.0))
        }
        "mute_volume" => {
            let muted = args["muted"].as_bool().unwrap_or(true);
            volume_mute(muted).map(|_| {
                if muted {
                    "Muted system volume".to_string()
                } else {
                    "Unmuted system volume".to_string()
                }
            })
        }
        "get_volume" => {
            volume_get().map(|v| format!("Current master volume: {:.0}%", v * 100.0))
        }
        "launch_app" => {
            let target = args["target"].as_str().unwrap_or("");
            open(target).map(|_| format!("Launched '{target}'"))
        }
        "get_system_info" => Ok(get_system_info()),
        "get_system_stats" => Ok(get_system_stats()),
        "get_battery_info" => Ok(get_battery_info()),
        "list_processes" => {
            let sort_by = args["sort_by"].as_str().unwrap_or("memory");
            Ok(list_processes(sort_by))
        }
        "kill_process" => {
            let name = args["name"].as_str().unwrap_or("");
            kill_process(name)
        }
        "read_clipboard" => crate::clipboard::read_clipboard_text(),
        "copy_to_clipboard" => {
            let text = args["text"].as_str().unwrap_or("");
            crate::clipboard::write_clipboard_text(text).map(|_| format!("Copied {} characters to clipboard", text.len()))
        }
        "search_files" => {
            let query = args["query"].as_str().unwrap_or("");
            let dir = args["directory"].as_str();
            let matches = crate::files::search_files(query, dir)?;
            serde_json::to_string_pretty(&matches).map_err(|e| e.to_string())
        }
        "read_file" => {
            let path = args["path"].as_str().unwrap_or("");
            crate::files::read_file(path)
        }
        "write_file" => {
            let path = args["path"].as_str().unwrap_or("");
            let content = args["content"].as_str().unwrap_or("");
            crate::files::write_file(path, content)
        }
        "append_to_file" => {
            let path = args["path"].as_str().unwrap_or("");
            let content = args["content"].as_str().unwrap_or("");
            crate::files::append_to_file(path, content)
        }
        "list_directory" => {
            let path = args["path"].as_str();
            let entries = crate::files::list_directory(path)?;
            serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())
        }
        "set_pet_mood" => {
            let mood = args["mood"].as_str().unwrap_or("happy");
            Ok(format!("Changed pet mood to {mood}"))
        }
        _ => Err(format!("Unknown tool action: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_titles_are_excluded() {
        assert!(is_own_title("Dex Pet"));
        assert!(is_own_title("Dex Chat"));
        assert!(!is_own_title("Dexter's Laboratory"));
        assert!(!is_own_title("Notepad"));
    }

    #[test]
    fn window_summary_never_panics() {
        // Touches the real desktop, but must never panic on any machine.
        let _ = window_summary();
    }

    #[test]
    fn time_and_date_render() {
        let t = time_now();
        assert!(t.contains(':'), "got: {t}");
        let d = date_now();
        assert!(d.contains(','), "got: {d}");
    }

    #[test]
    fn system_info_renders_keys() {
        let info = get_system_info();
        assert!(info.contains("Time:"), "info: {info}");
        assert!(info.contains("Date:"), "info: {info}");
        assert!(info.contains("Master Volume:"), "info: {info}");
        assert!(info.contains("Visible Windows:"), "info: {info}");
    }

    #[test]
    fn execute_action_handles_safe_tools() {
        let res = execute_action("get_system_info", &serde_json::json!({})).unwrap();
        assert!(res.contains("Time:"));

        let res = execute_action("set_pet_mood", &serde_json::json!({"mood": "happy"})).unwrap();
        assert_eq!(res, "Changed pet mood to happy");

        let err = execute_action("non_existent_tool", &serde_json::json!({})).unwrap_err();
        assert!(err.contains("Unknown tool action"));
    }
}
