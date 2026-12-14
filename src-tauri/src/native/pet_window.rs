//! Native Windows Desktop Pet ("widget") Lifecycle, Positioning & Multi-Monitor Recovery
//!
//! Ensures the transparent, always-on-top desktop companion window (`widget`)
//! spawns reliably on a visible monitor work area, persists its position,
//! recovers cleanly from off-screen/resolution changes, and never duplicates.

use crate::storage::Database;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition};

const PET_POS_KV_KEY: &str = "pet_window_position";
const DEFAULT_MARGIN_PX: i32 = 24;
const MIN_VISIBLE_OVERLAP_PX: i32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WorkArea {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(1)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(1)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetWindowInfo {
    pub exists: bool,
    pub visible: bool,
    pub always_on_top: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
struct SavedPosition {
    x: i32,
    y: i32,
}

/// Compute default bottom-right placement inside the primary monitor's work area.
pub fn compute_default_pet_position(
    work_area: WorkArea,
    pet_width: i32,
    pet_height: i32,
    margin: i32,
) -> (i32, i32) {
    let x = (work_area.right - pet_width - margin).max(work_area.left);
    let y = (work_area.bottom - pet_height - margin).max(work_area.top);
    (x, y)
}

/// Validate a candidate `(x, y)` against available monitor work areas.
/// If the pet would be off-screen (less than `MIN_VISIBLE_OVERLAP_PX` visible on any monitor),
/// fall back to the primary monitor's default bottom-right placement.
pub fn clamp_position_to_monitors(
    x: i32,
    y: i32,
    pet_width: i32,
    pet_height: i32,
    monitors: &[WorkArea],
) -> (i32, i32) {
    let Some(primary) = monitors.first().copied() else {
        return (x.max(0), y.max(0));
    };

    let visible_on_any = monitors.iter().any(|m| {
        // Saturating: corrupt saved coordinates near i32 extremes must not
        // wrap into a false "visible" (or panic in debug/profile-abort).
        let overlap_x = x.saturating_add(pet_width).min(m.right) - x.max(m.left);
        let overlap_y = y.saturating_add(pet_height).min(m.bottom) - y.max(m.top);
        overlap_x >= MIN_VISIBLE_OVERLAP_PX && overlap_y >= MIN_VISIBLE_OVERLAP_PX
    });

    if visible_on_any {
        (x, y)
    } else {
        compute_default_pet_position(primary, pet_width, pet_height, DEFAULT_MARGIN_PX)
    }
}

/// Re-validate the pet against the current monitor topology and move it back
/// into a visible work area when needed. Safe to call repeatedly: it only
/// moves the window when the clamp actually changes the position.
///
/// Called on `ScaleFactorChanged` (moving between a 100 % and a 150 % display
/// changes the physical size of the window) and by the topology watchdog when
/// a monitor is added, removed, or resized.
pub fn reclamp_pet_window(app: &AppHandle) -> Option<(i32, i32)> {
    let win = app.get_webview_window("widget")?;
    let pos = win.outer_position().ok()?;
    let size = win.outer_size().ok()?;
    let monitors = collect_monitor_work_areas(&win);
    if monitors.is_empty() {
        return None;
    }
    let (x, y) = clamp_position_to_monitors(
        pos.x,
        pos.y,
        size.width as i32,
        size.height as i32,
        &monitors,
    );
    if (x, y) != (pos.x, pos.y) {
        // Persist/report only AFTER the move actually succeeded: the old
        // code saved the target position and logged success even when
        // set_position failed, poisoning the saved coordinates.
        if let Err(e) = win.set_position(PhysicalPosition::new(x, y)) {
            log::warn!(target: "pet", "pet re-clamp move failed: {e}");
            return Some((pos.x, pos.y));
        }
        save_pet_position(x, y);
        log::info!(
            target: "pet",
            "pet re-clamped after display change: ({}, {}) -> ({}, {})",
            pos.x, pos.y, x, y
        );
    }
    Some((x, y))
}

/// Signature of the monitor work-area set, used to detect topology changes.
fn monitor_signature(monitors: &[WorkArea]) -> String {
    monitors
        .iter()
        .map(|m| format!("{}:{}:{}x{}", m.left, m.top, m.width(), m.height()))
        .collect::<Vec<_>>()
        .join("|")
}

/// True while a native drag thread owns the window (watchdog must not
/// reclamp mid-drag and fight the user's cursor).
#[cfg(target_os = "windows")]
fn drag_active() -> bool {
    matches!(drag_stop_cell().lock(), Ok(slot) if slot.is_some())
}

#[cfg(not(target_os = "windows"))]
fn drag_active() -> bool {
    false
}

/// Watch for monitor/DPI topology changes and keep the pet reachable.
///
/// Runs on a small dedicated thread (5 s cadence) because Windows offers
/// `WM_DISPLAYCHANGE`/`WM_DPICHANGED` to the window proc, which Tauri exposes
/// only partially. Polling the work areas is cheap and catches dock/undock,
/// projection, resolution changes and monitor hot-plug in every case.
pub fn spawn_topology_watchdog(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            // Supervised iteration: a panic in monitor enumeration or
            // reclamping must not silently kill the watchdog thread.
            let app_ref = &app;
            let last_ref = &mut last;
            let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let Some(win) = app_ref.get_webview_window("widget") else {
                    return;
                };
                let monitors = collect_monitor_work_areas(&win);
                let signature = monitor_signature(&monitors);
                if signature.is_empty() {
                    return;
                }
                if last_ref.is_empty() {
                    // First sample: establish the baseline AND reclamp —
                    // the window may already be off-screen (monitor
                    // removed while Dex was closed).
                    *last_ref = signature;
                    if !drag_active() {
                        reclamp_pet_window(app_ref);
                    }
                    return;
                }
                if signature != *last_ref {
                    log::info!(
                        target: "pet",
                        "display topology changed ({} work areas)", monitors.len()
                    );
                    *last_ref = signature;
                    if !drag_active() {
                        reclamp_pet_window(app_ref);
                    }
                }
            }))
            .is_err();
            if panicked {
                log::error!(target: "pet", "topology watchdog iteration panicked; continuing");
            }
        }
    });
}

pub fn save_pet_position(x: i32, y: i32) {
    if Database::shared().is_none() {
        log::warn!(target: "pet", "pet position not persisted (database unavailable)");
        return;
    }
    if let Some(db) = Database::shared() {
        match serde_json::to_string(&SavedPosition { x, y }) {
            Ok(json) => {
                if let Err(e) = db.set_kv(PET_POS_KV_KEY, &json) {
                    log::warn!(target: "pet", "failed to persist the pet position: {e}");
                }
            }
            Err(e) => log::warn!(target: "pet", "failed to serialize the pet position: {e}"),
        }
    }
}

pub fn load_pet_position() -> Option<(i32, i32)> {
    let db = Database::shared()?;
    let raw = db.get_kv(PET_POS_KV_KEY)?;
    let parsed = serde_json::from_str::<SavedPosition>(&raw).ok()?;
    Some((parsed.x, parsed.y))
}

fn collect_monitor_work_areas(win: &tauri::WebviewWindow) -> Vec<WorkArea> {
    let mut areas = Vec::new();
    if let Ok(Some(primary)) = win.primary_monitor() {
        let wa = primary.work_area();
        areas.push(WorkArea {
            left: wa.position.x,
            top: wa.position.y,
            right: wa.position.x + wa.size.width as i32,
            bottom: wa.position.y + wa.size.height as i32,
        });
    }
    if let Ok(all) = win.available_monitors() {
        for m in all {
            let wa = m.work_area();
            let area = WorkArea {
                left: wa.position.x,
                top: wa.position.y,
                right: wa.position.x + wa.size.width as i32,
                bottom: wa.position.y + wa.size.height as i32,
            };
            if !areas.contains(&area) {
                areas.push(area);
            }
        }
    }
    areas
}

#[cfg(target_os = "windows")]
fn ensure_hwnd_visible_topmost(win: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, SetWindowPos, ShowWindow,
        GWL_EXSTYLE, GWL_STYLE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    };
    if let Ok(raw_hwnd) = win.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let vis = IsWindowVisible(hwnd).as_bool();
            let iconic = IsIconic(hwnd).as_bool();
            let mut rect = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rect);
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let mut cloaked: u32 = 0;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            log::debug!(
                target: "pet",
                "[Dex][pet_hwnd] hwnd={:?} visible={} iconic={} cloaked={} rect=({},{})..({},{}) style=0x{:08x} ex_style=0x{:08x}",
                raw_hwnd.0, vis, iconic, cloaked, rect.left, rect.top, rect.right, rect.bottom, style, ex_style
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn ensure_hwnd_visible_topmost(_win: &tauri::WebviewWindow) {}

/// Initialize and reveal the native desktop pet window (`widget`) on startup.
/// Places it cleanly on a valid monitor work area without stealing keyboard focus.
pub fn init_pet_window(app: &AppHandle) -> Result<PetWindowInfo, String> {
    let win = app
        .get_webview_window("widget")
        .ok_or_else(|| "Desktop pet window ('widget') not found".to_string())?;

    let size = win
        .outer_size()
        .map(|s| (s.width as i32, s.height as i32))
        .unwrap_or((260, 320));

    let monitors = collect_monitor_work_areas(&win);
    let (target_x, target_y) = if let Some((saved_x, saved_y)) = load_pet_position() {
        clamp_position_to_monitors(saved_x, saved_y, size.0, size.1, &monitors)
    } else if let Some(primary) = monitors.first().copied() {
        compute_default_pet_position(primary, size.0, size.1, DEFAULT_MARGIN_PX)
    } else {
        (100, 100)
    };

    if win.is_minimized().unwrap_or(false) {
        win.unminimize().map_err(|e| format!("Failed to unminimize pet window: {e}"))?;
    }
    win.set_position(PhysicalPosition::new(target_x, target_y))
        .map_err(|e| format!("Failed to position pet window: {e}"))?;
    win.set_always_on_top(true)
        .map_err(|e| format!("Failed to set pet window always-on-top: {e}"))?;
    let _ = win.set_skip_taskbar(true);
    win.show().map_err(|e| format!("Failed to show pet window: {e}"))?;
    ensure_hwnd_visible_topmost(&win);

    get_pet_window_info(app)
}

pub fn show_pet_window(app: &AppHandle) -> Result<(), String> {
    let win = app
        .get_webview_window("widget")
        .ok_or_else(|| "Desktop pet window ('widget') not found".to_string())?;
    if win.is_minimized().unwrap_or(false) {
        win.unminimize().map_err(|e| format!("Failed to unminimize pet window: {e}"))?;
    }
    win.set_always_on_top(true)
        .map_err(|e| format!("Failed to set pet window always-on-top: {e}"))?;
    let _ = win.set_skip_taskbar(true);
    win.show().map_err(|e| format!("Failed to show pet window: {e}"))?;
    ensure_hwnd_visible_topmost(&win);
    if !win.is_visible().unwrap_or(false) {
        return Err("Pet window show did not take effect".to_string());
    }
    Ok(())
}

pub fn hide_pet_window(app: &AppHandle) -> Result<(), String> {
    let win = app
        .get_webview_window("widget")
        .ok_or_else(|| "Desktop pet window ('widget') not found".to_string())?;
    win.hide().map_err(|e| format!("Failed to hide pet window: {e}"))
}

pub fn toggle_pet_window(app: &AppHandle) -> Result<bool, String> {
    let win = app
        .get_webview_window("widget")
        .ok_or_else(|| "Desktop pet window ('widget') not found".to_string())?;
    if win.is_visible().unwrap_or(false) {
        win.hide().map_err(|e| format!("Failed to hide pet window: {e}"))?;
        Ok(win.is_visible().unwrap_or(true))
    } else {
        show_pet_window(app)?;
        Ok(win.is_visible().unwrap_or(false))
    }
}

pub fn get_pet_window_info(app: &AppHandle) -> Result<PetWindowInfo, String> {
    let Some(win) = app.get_webview_window("widget") else {
        return Ok(PetWindowInfo {
            exists: false,
            visible: false,
            always_on_top: false,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        });
    };

    // Query failures are errors, not fabricated (0,0)/(260x320) values
    // presented as the real geometry.
    let pos = win
        .outer_position()
        .map_err(|e| format!("Failed to read pet window position: {e}"))?;
    let size = win
        .outer_size()
        .map_err(|e| format!("Failed to read pet window size: {e}"))?;

    Ok(PetWindowInfo {
        exists: true,
        visible: win.is_visible().unwrap_or(false),
        always_on_top: win.is_always_on_top().unwrap_or(false),
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
}

// ─── Native drag loop (main-process window movement) ────────────────────
// Mirrors the MiniCPM desk-pet architecture: the renderer only signals
// start/stop; a backend thread polls the global cursor position and moves
// the window with SetWindowPos. No per-frame IPC, so movement is smooth
// and the JS clip state simply tracks start/stop.
#[cfg(target_os = "windows")]
fn drag_stop_cell() -> &'static std::sync::Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>> {
    static CELL: std::sync::OnceLock<std::sync::Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>> =
        std::sync::OnceLock::new();
    CELL.get_or_init(|| std::sync::Mutex::new(None))
}

#[cfg(target_os = "windows")]
fn drag_thread_cell() -> &'static std::sync::Mutex<Option<std::thread::JoinHandle<()>>> {
    static CELL: std::sync::OnceLock<std::sync::Mutex<Option<std::thread::JoinHandle<()>>>> =
        std::sync::OnceLock::new();
    CELL.get_or_init(|| std::sync::Mutex::new(None))
}

#[cfg(target_os = "windows")]
pub fn start_pet_drag(app: &AppHandle) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };

    let win = app
        .get_webview_window("widget")
        .ok_or_else(|| "Desktop pet window ('widget') not found".to_string())?;
    let hwnd = HWND(win.hwnd().map_err(|e| e.to_string())?.0);

    // Stop any previous drag thread first.
    end_pet_drag();

    let (off_x, off_y) = unsafe {
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor).map_err(|e| e.to_string())?;
        let mut rect = windows::Win32::Foundation::RECT::default();
        GetWindowRect(hwnd, &mut rect).map_err(|e| e.to_string())?;
        (rect.left - cursor.x, rect.top - cursor.y)
    };

    let stop = Arc::new(AtomicBool::new(false));
    match drag_stop_cell().lock() {
        Ok(mut slot) => {
            *slot = Some(stop.clone());
        }
        Err(_) => {
            stop.store(true, Ordering::SeqCst);
            return Err("Drag thread slot unavailable".to_string());
        }
    }
    let hwnd_raw = hwnd.0 as isize;
    let stop_in_thread = stop.clone();

    let handle = std::thread::spawn(move || {
        let stop = stop_in_thread;
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        // Safety bound: auto-stop after 30s so a missed mouse-up (focus
        // loss) cannot leave a polling thread moving the window forever.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut iteration: u32 = 0;
        while !stop.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            iteration += 1;
            unsafe {
                // Window destroyed/recreated mid-drag: never move a stale
                // (possibly reused) HWND.
                if !windows::Win32::UI::WindowsAndMessaging::IsWindow(hwnd).as_bool() {
                    break;
                }
                // Missed mouse-up: once the button is released the drag is
                // over even if the stop IPC never arrived (grace period
                // lets the initial pointerdown settle).
                if iteration > 5
                    && (windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(
                        windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0 as i32,
                    ) as u16
                        & 0x8000)
                        == 0
                {
                    break;
                }
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND(std::ptr::null_mut()),
                        cursor.x + off_x,
                        cursor.y + off_y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        // Final position persistence on EVERY exit path (stop flag, button
        // release, deadline, window gone): the throttled Moved-event save
        // loses the last ≤500ms of drag movement otherwise.
        unsafe {
            if windows::Win32::UI::WindowsAndMessaging::IsWindow(hwnd).as_bool() {
                let mut rect = windows::Win32::Foundation::RECT::default();
                if GetWindowRect(hwnd, &mut rect).is_ok() {
                    save_pet_position(rect.left, rect.top);
                }
            }
        }
    });
    match drag_thread_cell().lock() {
        Ok(mut slot) => {
            *slot = Some(handle);
        }
        Err(_) => {
            // Handle lost: stop the orphan immediately; it exits on its
            // next iteration and still saves the final position.
            stop.store(true, Ordering::SeqCst);
            return Err("Drag thread handle could not be stored".to_string());
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn start_pet_drag(_app: &AppHandle) -> Result<(), String> {
    Ok(())
}

pub fn end_pet_drag() {
    #[cfg(target_os = "windows")]
    {
        if let Ok(mut slot) = drag_stop_cell().lock() {
            if let Some(stop) = slot.take() {
                stop.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        // Join so the old thread cannot overlap a new drag (both calling
        // SetWindowPos), and so its final-position save has completed
        // before end_pet_drag returns.
        let handle = drag_thread_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

/// Window rect + true work area (excluding taskbar) of the pet's current
/// monitor, for edge physics. Tauri's JS `workArea` reports the full
/// monitor size on this setup, which breaks bottom-edge detection.
#[derive(Debug, Clone, Serialize)]
pub struct PetGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub work_x: i32,
    pub work_y: i32,
    pub work_w: i32,
    pub work_h: i32,
}

pub fn pet_window_geometry(app: &AppHandle) -> Result<PetGeometry, String> {
    let win = app
        .get_webview_window("widget")
        .ok_or_else(|| "Desktop pet window ('widget') not found".to_string())?;

    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
        let hwnd = HWND(win.hwnd().map_err(|e| e.to_string())?.0);
        unsafe {
            let mut rect = RECT::default();
            GetWindowRect(hwnd, &mut rect).map_err(|e| e.to_string())?;
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut mi).ok().map_err(|e| e.to_string())?;
            Ok(PetGeometry {
                x: rect.left,
                y: rect.top,
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
                work_x: mi.rcWork.left,
                work_y: mi.rcWork.top,
                work_w: mi.rcWork.right - mi.rcWork.left,
                work_h: mi.rcWork.bottom - mi.rcWork.top,
            })
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let pos = win.outer_position().map_err(|e| e.to_string())?;
        let size = win.outer_size().map_err(|e| e.to_string())?;
        let (wx, wy, ww, wh) = win
            .primary_monitor()
            .ok()
            .flatten()
            .map(|m| {
                let wa = m.work_area();
                (wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32)
            })
            .unwrap_or((0, 0, size.width as i32, size.height as i32));
        Ok(PetGeometry {
            x: pos.x,
            y: pos.y,
            width: size.width as i32,
            height: size.height as i32,
            work_x: wx,
            work_y: wy,
            work_w: ww,
            work_h: wh,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> WorkArea {
        WorkArea { left, top, right, bottom }
    }

    #[test]
    fn default_position_uses_bottom_right_of_work_area() {
        let (x, y) = compute_default_pet_position(area(0, 0, 1920, 1040), 260, 320, 24);
        assert_eq!((x, y), (1920 - 260 - 24, 1040 - 320 - 24));
    }

    #[test]
    fn primary_monitor_second_in_list_is_respected() {
        // Secondary display to the left of the primary: the pet parked there
        // must stay put instead of being yanked to the primary.
        let monitors = [
            area(0, 0, 1920, 1040),
            area(-2560, -200, 0, 1240),
        ];
        let (x, y) = clamp_position_to_monitors(-2000, 500, 260, 320, &monitors);
        assert_eq!((x, y), (-2000, 500));
    }

    #[test]
    fn fully_offscreen_position_falls_back_to_primary() {
        let (x, y) = clamp_position_to_monitors(9000, 9000, 260, 320, &[area(0, 0, 1920, 1040)]);
        assert_eq!((x, y), (1920 - 260 - 24, 1040 - 320 - 24));
    }

    #[test]
    fn partially_visible_pet_is_kept_when_overlap_is_enough() {
        // 100 px of the pet still on screen: user can grab it, keep it.
        let (x, y) = clamp_position_to_monitors(1820, 500, 260, 320, &[area(0, 0, 1920, 1040)]);
        assert_eq!((x, y), (1820, 500));
    }

    #[test]
    fn tiny_overlap_snaps_back() {
        // Only 10 px visible is not reachable enough.
        let (x, y) = clamp_position_to_monitors(1910, 500, 260, 320, &[area(0, 0, 1920, 1040)]);
        assert_eq!((x, y), (1920 - 260 - 24, 1040 - 320 - 24));
    }

    #[test]
    fn dpi_scaled_monitor_geometry_keeps_pet_inside() {
        // A 4K panel at 150 % reports a 2560x1440 logical work area.
        let (x, y) = clamp_position_to_monitors(2540, 1400, 260, 320, &[area(0, 0, 2560, 1400)]);
        assert_eq!((x, y), (2560 - 260 - 24, 1400 - 320 - 24));
    }

    #[test]
    fn topology_signature_changes_with_layout() {
        let a = [area(0, 0, 1920, 1040)];
        let b = [area(0, 0, 1920, 1040), area(1920, 0, 3840, 1040)];
        assert_ne!(monitor_signature(&a), monitor_signature(&b));
        assert_eq!(monitor_signature(&a), monitor_signature(&a));
    }
}
