//! OS integration — Win32 active window + process management.
//!
//! Ported from the egui version's `os/win32.rs` and `os/process.rs`.

use std::process::Command;

// ── Process management via sysinfo ──

fn normalize_name(name: &str) -> String {
    name.trim().to_lowercase().replace(".exe", "")
}

/// Kill every process whose (normalized) name equals `name`.
pub fn kill_process_by_name(name: &str) -> Result<(), String> {
    let target = normalize_name(name);
    if target.is_empty() {
        return Err("empty process name".into());
    }

    let mut sys = sysinfo::System::new_all();
    sys.refresh_processes();

    let candidates: Vec<_> = sys
        .processes()
        .values()
        .filter(|p| normalize_name(p.name()) == target)
        .collect();

    if candidates.is_empty() {
        return Err(format!("no running process found matching '{name}'"));
    }

    let mut killed_any = false;
    for proc in candidates {
        if proc.kill() {
            killed_any = true;
        }
    }

    if killed_any {
        Ok(())
    } else {
        Err(format!(
            "process(es) for '{name}' found but could not be killed (access denied?)"
        ))
    }
}

/// Launch a program and return its PID.
pub fn launch_app(path_or_cmd: &str) -> Result<u32, String> {
    let trimmed = path_or_cmd.trim();
    if trimmed.is_empty() {
        return Err("empty launch command".into());
    }

    let mut parts = trimmed.split_whitespace();
    let program = parts
        .next()
        .ok_or_else(|| "empty launch command".to_string())?;
    let args: Vec<&str> = parts.collect();

    let child = Command::new(program)
        .args(&args)
        .spawn()
        .map_err(|e| format!("failed to launch '{trimmed}': {e}"))?;

    Ok(child.id())
}

// ── Win32 active window (Windows-only) ──

/// Return the title of the currently focused (foreground) window.
///
/// Returns an empty string on non-Windows, no foreground window, or Win32 failure.
pub fn get_active_window_title() -> String {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

        const MAX_TITLE_LEN: usize = 512;

        unsafe {
            let hwnd: HWND = GetForegroundWindow();
            if hwnd == HWND::default() {
                return String::new();
            }

            let mut buf = [0u16; MAX_TITLE_LEN];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len <= 0 {
                return String::new();
            }
            let len = (len as usize).min(MAX_TITLE_LEN);
            String::from_utf16_lossy(&buf[..len])
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        String::new()
    }
}
