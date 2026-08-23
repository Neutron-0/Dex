//! Windows OS integration for Dex.
//!
//! - Auto-start: registers/unregisters the app in the current user's
//!   `HKCU\...\CurrentVersion\Run` key so it launches on boot.
//! - Window opacity: `apply_window_opacity` uses `SetLayeredWindowAttributes`
//!   and is meant ONLY for the opaque chat/settings windows. The pet window's
//!   opacity is handled separately in the renderer via per-pixel alpha — do
//!   NOT call `apply_window_opacity` on the pet HWND: setting an alpha mask on
//!   a per-pixel-alpha window would blank it out entirely.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, COLORREF, HWND, POINT, RECT, WIN32_ERROR};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, GWL_EXSTYLE,
    LWA_ALPHA, WS_EX_LAYERED,
};

/// Registry entry the Run key lives under.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Value name written into the Run key.
const VALUE_NAME: &str = "DexPet";
/// ERROR_FILE_NOT_FOUND — fine when there is nothing to delete.
const ERROR_FILE_NOT_FOUND: u32 = 2;
/// ERROR_ALREADY_EXISTS — the named mutex already belongs to another instance.
const ERROR_ALREADY_EXISTS: u32 = 183;

/// Owns the process-wide mutex; dropping it releases the lock. `None` means
/// another Dex instance already holds it.
pub struct SingleInstance {
    _handle: windows::Win32::Foundation::HANDLE,
}

/// Acquire a named mutex so only one Dex process runs at a time (P2-1).
/// A second launch (auto-start + manual double-click) exits instead of
/// spawning a duplicate pet and tray.
pub fn acquire_single_instance() -> Option<SingleInstance> {
    let name = "Local\\DexPet.SingleInstance";
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) }.ok()?;
    let already = unsafe { GetLastError().0 } == ERROR_ALREADY_EXISTS;
    if already {
        None
    } else {
        Some(SingleInstance { _handle: handle })
    }
}

/// Add or remove the auto-start entry, depending on `enabled`.
pub fn set_auto_start(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
        enable_auto_start(&format!("\"{}\"", exe.display()))
    } else {
        disable_auto_start()
    }
}

/// Null-terminated UTF-16 for Win32.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check(code: WIN32_ERROR, what: &str) -> Result<(), String> {
    if code.is_ok() {
        Ok(())
    } else {
        Err(format!("{what} failed (error {})", code.0))
    }
}

fn enable_auto_start(cmd: &str) -> Result<(), String> {
    let key_wide = wide(RUN_KEY);
    let name_wide = wide(VALUE_NAME);
    // REG_SZ data: UTF-16 + null terminator, as bytes.
    let data: Vec<u8> = wide(cmd).iter().flat_map(|u| u.to_le_bytes()).collect();

    unsafe {
        let mut key = HKEY::default();
        let code = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_wide.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        check(code, "open Run key")?;

        let code = RegSetValueExW(key, PCWSTR(name_wide.as_ptr()), 0, REG_SZ, Some(&data));
        let _ = RegCloseKey(key);
        check(code, "write Run value")
    }
}

fn disable_auto_start() -> Result<(), String> {
    let key_wide = wide(RUN_KEY);
    let name_wide = wide(VALUE_NAME);

    unsafe {
        let mut key = HKEY::default();
        let code = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_wide.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        check(code, "open Run key")?;

        let code = RegDeleteValueW(key, PCWSTR(name_wide.as_ptr()));
        let _ = RegCloseKey(key);
        if code.is_ok() || code.0 == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("remove Run value failed (error {})", code.0))
        }
    }
}

/// Find a top-level window by title. The pet window is titled "Dex Pet".
pub fn find_window(title: &str) -> Option<isize> {
    let title_wide = wide(title);
    unsafe {
        match FindWindowW(None, PCWSTR(title_wide.as_ptr())) {
            Ok(hwnd) if !hwnd.0.is_null() => Some(hwnd.0 as isize),
            _ => None,
        }
    }
}

/// Apply a 0.0..=1.0 opacity to the given window. Best effort — errors are
/// ignored. Non-layered windows (chat/settings) are given `WS_EX_LAYERED`
/// first, otherwise `SetLayeredWindowAttributes` silently does nothing.
pub fn apply_window_opacity(hwnd: isize, opacity: f32) {
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if style as u32 & WS_EX_LAYERED.0 == 0 {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as i32);
        }
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
    }
}

/// Work area (in physical pixels) of the monitor containing `(x, y)` — used to
/// clamp companion windows and popups so they never open off-screen.
/// Returns `(left, top, width, height)` or all zeros when it can't be found.
pub fn monitor_work_area_px(x: f32, y: f32) -> (i32, i32, i32, i32) {
    unsafe {
        let pt = POINT {
            x: x as i32,
            y: y as i32,
        };
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return (0, 0, 0, 0);
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let r = info.rcWork;
            return (r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
    }
    (0, 0, 0, 0)
}
