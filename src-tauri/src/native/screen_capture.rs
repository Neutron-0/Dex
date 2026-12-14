//! Win32 GDI Screen Capture

use base64::Engine;
use image::{ImageBuffer, Rgba};
use std::io::Cursor;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    GetDIBits, ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, COLORONCOLOR, DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, GetWindowRect, SM_CXSCREEN, SM_CXVIRTUALSCREEN,
    SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

/// Virtual-screen rectangle `(x, y, width, height)` covering every monitor,
/// falling back to the primary screen when virtual metrics are unavailable.
pub fn virtual_screen_rect() -> (i32, i32, i32, i32) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw > 0 && vh > 0 {
            (vx, vy, vw, vh)
        } else {
            (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
        }
    }
}

pub fn capture_screen_base64() -> Result<(String, usize), String> {
    let (x, y, width, height) = virtual_screen_rect();
    capture_region_base64(x, y, width, height)
}

/// Coarse grid used by [`screen_signature`]. A 96x54 grid is cheap to hash and
/// averages ~20x20 screen pixels per cell, so single-pixel noise (cursor
/// blink, caret) cannot masquerade as a full screen change.
pub const FINGERPRINT_COLS: i32 = 96;
pub const FINGERPRINT_ROWS: i32 = 54;

/// Downsampled luminance fingerprint of the desktop, used to wait for the
/// screen to change (or settle) after an action instead of sleeping blindly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenSignature {
    /// Quantized luminance per cell, row-major, `FINGERPRINT_COLS * FINGERPRINT_ROWS`.
    pub cells: Vec<u8>,
    /// Stable hash of `cells` for cheap logging/telemetry.
    pub hash: u64,
}

impl ScreenSignature {
    /// Number of cells whose luminance differs by more than `luma_delta`.
    pub fn changed_cells(&self, other: &Self, luma_delta: u8) -> usize {
        self.cells
            .iter()
            .zip(other.cells.iter())
            .filter(|(a, b)| a.abs_diff(**b) > luma_delta)
            .count()
    }

    /// True when the change is large enough to be a real UI update rather than
    /// a caret/cursor artefact: at least 4 cells and 0.3% of the grid.
    pub fn is_meaningful_change(&self, other: &Self) -> bool {
        let total = self.cells.len().max(1);
        let threshold = ((total as f64) * 0.003).ceil() as usize;
        self.changed_cells(other, 8) >= threshold.max(4)
    }
}

/// Capture a coarse luminance signature of the whole virtual desktop.
///
/// Uses `StretchBlt` straight into a 96x54 bitmap, so each call costs a tiny
/// DIB copy instead of a full-resolution screenshot + PNG encode — safe to
/// poll a few times per second.
pub fn screen_signature() -> Result<ScreenSignature, String> {
    let (x, y, width, height) = virtual_screen_rect();
    if width <= 0 || height <= 0 {
        return Err("Invalid screen dimensions".into());
    }

    unsafe {
        let hdc_screen: HDC = GetDC(HWND(std::ptr::null_mut()));
        if hdc_screen.0.is_null() {
            return Err("Failed to acquire screen DC".into());
        }
        let hdc_mem: HDC = CreateCompatibleDC(hdc_screen);
        let hbm: HBITMAP = CreateCompatibleBitmap(hdc_screen, FINGERPRINT_COLS, FINGERPRINT_ROWS);
        let old_bmp = SelectObject(hdc_mem, hbm);

        let _ = SetStretchBltMode(hdc_mem, COLORONCOLOR);
        let stretched = StretchBlt(
            hdc_mem,
            0,
            0,
            FINGERPRINT_COLS,
            FINGERPRINT_ROWS,
            hdc_screen,
            x,
            y,
            width,
            height,
            SRCCOPY,
        );

        let mut raw_bytes = vec![0u8; (FINGERPRINT_COLS * FINGERPRINT_ROWS * 4) as usize];
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: FINGERPRINT_COLS,
                biHeight: -FINGERPRINT_ROWS,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(
            hdc_mem,
            hbm,
            0,
            FINGERPRINT_ROWS as u32,
            Some(raw_bytes.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc_mem, old_bmp);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);

        if !stretched.as_bool() || lines == 0 {
            return Err("Failed to sample screen for change detection".into());
        }

        let mut cells = Vec::with_capacity((FINGERPRINT_COLS * FINGERPRINT_ROWS) as usize);
        for chunk in raw_bytes.as_chunks::<4>().0 {
            // BITMAPINFO with BI_RGB is BGRX; luma weights on R/G/B.
            let luma = (chunk[2] as u32 * 299 + chunk[1] as u32 * 587 + chunk[0] as u32 * 114) / 1000;
            // 5-bit quantization tolerates small antialiasing/animation noise.
            cells.push((luma >> 3) as u8);
        }

        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for cell in &cells {
            hash ^= *cell as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }

        Ok(ScreenSignature { cells, hash })
    }
}


pub fn capture_region_jpeg_base64(x: i32, y: i32, width: i32, height: i32) -> Result<(String, usize), String> {
    capture_region_jpeg_base64_scaled(x, y, width, height, width, height)
}

/// Capture a region and JPEG-encode it, optionally downscaling to
/// `target_width` x `target_height`.
///
/// The raw bitmap path allocates `width * height * 4` bytes plus an RGB
/// copy, so a huge window is a memory amplifier. The scaled variant lets
/// callers (the local HTTP bridge) bound the working-set size while still
/// returning a usable image.
pub fn capture_region_jpeg_base64_scaled(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    target_width: i32,
    target_height: i32,
) -> Result<(String, usize), String> {
    if width <= 0 || height <= 0 {
        return Err("Invalid screenshot dimensions".into());
    }
    if target_width <= 0 || target_height <= 0 {
        return Err("Invalid screenshot target dimensions".into());
    }
    // Cap total pixels so width*height*4 allocations stay bounded and
    // i32-overlap-free even for absurd virtual-screen rects. The target
    // size drives the actual allocation, so it is capped separately:
    // 16Mpx ≈ 64 MiB raw (callers downscale to ~4-8Mpx in practice).
    if (width as i64).saturating_mul(height as i64) > 64_000_000
        || (target_width as i64).saturating_mul(target_height as i64) > 16_000_000
    {
        return Err("Screenshot dimensions too large".into());
    }

    unsafe {
        let hdc_screen: HDC = GetDC(HWND(std::ptr::null_mut()));
        let hdc_mem: HDC = CreateCompatibleDC(hdc_screen);
        let hbm: HBITMAP = CreateCompatibleBitmap(hdc_screen, target_width, target_height);
        let old_bmp = SelectObject(hdc_mem, hbm);

        if target_width == width && target_height == height {
            let _ = BitBlt(hdc_mem, 0, 0, width, height, hdc_screen, x, y, SRCCOPY);
        } else {
            let _ = SetStretchBltMode(hdc_mem, COLORONCOLOR);
            let _ = StretchBlt(
                hdc_mem,
                0,
                0,
                target_width,
                target_height,
                hdc_screen,
                x,
                y,
                width,
                height,
                SRCCOPY,
            );
        }

        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: target_width,
                biHeight: -target_height, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut raw_bytes = vec![0u8; (target_width * target_height * 4) as usize];
        let lines = GetDIBits(
            hdc_mem,
            hbm,
            0,
            target_height as u32,
            Some(raw_bytes.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc_mem, old_bmp);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);

        if lines == 0 {
            return Err("Failed to copy bitmap bits from GDI".into());
        }

        let mut rgb_bytes = Vec::with_capacity((target_width * target_height * 3) as usize);
        for chunk in raw_bytes.as_chunks::<4>().0 {
            rgb_bytes.push(chunk[2]); // R (from BGR)
            rgb_bytes.push(chunk[1]); // G
            rgb_bytes.push(chunk[0]); // B
        }

        let img: ImageBuffer<image::Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_raw(target_width as u32, target_height as u32, rgb_bytes)
                .ok_or_else(|| "Failed to construct ImageBuffer from raw bytes".to_string())?;

        let mut jpeg_bytes: Vec<u8> = Vec::new();
        img.write_to(&mut Cursor::new(&mut jpeg_bytes), image::ImageFormat::Jpeg)
            .map_err(|e| format!("Failed to encode JPEG: {e}"))?;

        let len = jpeg_bytes.len();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&jpeg_bytes);
        Ok((b64, len))
    }
}

pub fn capture_active_window_jpeg_base64() -> Result<(String, usize, i32, i32, i32, i32), String> {
    // ~4K: perception observes on every turn, so the working set must stay
    // modest (~32 MiB raw) even on huge virtual desktops.
    capture_active_window_jpeg_base64_limited(8_000_000)
}

/// Capture the active window, downscaling so the decoded bitmap never
/// exceeds `max_pixels`.
///
/// `max_pixels` bounds the working set: a 4K window is ~8.3 M pixels
/// (~33 MB raw bitmap + 25 MB RGB), and several concurrent captures would
/// otherwise multiply that. The returned rectangle still describes the
/// original window.
pub fn capture_active_window_jpeg_base64_limited(
    max_pixels: i64,
) -> Result<(String, usize, i32, i32, i32, i32), String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut rect = RECT::default();
        if !hwnd.0.is_null() && GetWindowRect(hwnd, &mut rect).is_ok() {
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            if width > 50 && height > 50 {
                let (tw, th) = scaled_dimensions(width, height, max_pixels);
                let (b64, len) = capture_region_jpeg_base64_scaled(
                    rect.left,
                    rect.top,
                    width,
                    height,
                    tw,
                    th,
                )?;
                return Ok((b64, len, rect.left, rect.top, width, height));
            }
        }
    }

    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let (tw, th) = scaled_dimensions(screen_w, screen_h, max_pixels);
    let (b64, len) = capture_region_jpeg_base64_scaled(0, 0, screen_w, screen_h, tw, th)?;
    Ok((b64, len, 0, 0, screen_w, screen_h))
}

/// Largest `w x h` that fits into `max_pixels`, preserving the aspect ratio.
fn scaled_dimensions(width: i32, height: i32, max_pixels: i64) -> (i32, i32) {
    let pixels = (width as i64).saturating_mul(height as i64);
    if max_pixels <= 0 || pixels <= max_pixels {
        return (width, height);
    }
    let scale = (max_pixels as f64 / pixels as f64).sqrt();
    let tw = ((width as f64 * scale).round() as i32).max(1);
    let th = ((height as f64 * scale).round() as i32).max(1);
    (tw, th)
}

pub fn capture_region_base64(x: i32, y: i32, width: i32, height: i32) -> Result<(String, usize), String> {
    if width <= 0 || height <= 0 {
        return Err("Invalid screenshot dimensions".into());
    }
    // Cap total pixels so width*height*4 allocations stay bounded and
    // i32-overlap-free even for absurd virtual-screen rects. This PNG path
    // always materializes the full region, so its cap is the tighter 16Mpx
    // (~64 MiB raw); the scaled JPEG path above bounds the target instead.
    if (width as i64).saturating_mul(height as i64) > 16_000_000 {
        return Err("Screenshot dimensions too large".into());
    }

    unsafe {
        let hdc_screen: HDC = GetDC(HWND(std::ptr::null_mut()));
        let hdc_mem: HDC = CreateCompatibleDC(hdc_screen);
        let hbm: HBITMAP = CreateCompatibleBitmap(hdc_screen, width, height);
        let old_bmp = SelectObject(hdc_mem, hbm);

        let _ = BitBlt(hdc_mem, 0, 0, width, height, hdc_screen, x, y, SRCCOPY);

        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut raw_bytes = vec![0u8; (width * height * 4) as usize];
        let lines = GetDIBits(
            hdc_mem,
            hbm,
            0,
            height as u32,
            Some(raw_bytes.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc_mem, old_bmp);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);

        if lines == 0 {
            return Err("Failed to copy bitmap bits from GDI".into());
        }

        // Convert BGRA to RGBA
        for chunk in raw_bytes.as_chunks_mut::<4>().0 {
            chunk.swap(0, 2);
            chunk[3] = 255;
        }

        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(width as u32, height as u32, raw_bytes)
                .ok_or_else(|| "Failed to construct ImageBuffer from raw bytes".to_string())?;

        let mut png_bytes: Vec<u8> = Vec::new();
        img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .map_err(|e| format!("Failed to encode PNG: {e}"))?;

        let len = png_bytes.len();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
        Ok((b64, len))
    }
}
