//! Win32 GDI & DWM screen capture engine for multimodal desktop vision.

use base64::Engine;
use image::{imageops::FilterType, ImageBuffer, Rgba};
use std::io::Cursor;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    HDC, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowRect, SM_CXSCREEN, SM_CYSCREEN,
};

/// Capture the primary monitor as a PNG image byte buffer.
pub fn capture_screen_png() -> Result<Vec<u8>, String> {
    unsafe {
        let hdc_screen = GetDC(None);
        if hdc_screen.is_invalid() {
            return Err("Failed to get desktop device context".to_string());
        }

        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        if width <= 0 || height <= 0 {
            ReleaseDC(None, hdc_screen);
            return Err("Invalid screen dimensions".to_string());
        }

        let res = capture_dc_rect(hdc_screen, 0, 0, width, height);
        ReleaseDC(None, hdc_screen);
        res
    }
}

/// Capture a specific application window by title match as a PNG image byte buffer.
pub fn capture_window_png(query: &str) -> Result<Vec<u8>, String> {
    let hwnd_val = crate::system::find_window_by_title(query)
        .ok_or_else(|| format!("Window matching '{query}' not found"))?;
    let hwnd = HWND(hwnd_val as *mut _);

    unsafe {
        // Try DWM extended frame bounds first (exact window rect without drop shadow)
        let mut rect = RECT::default();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut _ as *mut _,
            std::mem::size_of::<RECT>() as u32,
        );
        if hr.is_err() {
            let _ = GetWindowRect(hwnd, &mut rect);
        }

        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return Err(format!("Invalid window dimensions for '{query}'"));
        }

        let hdc_screen = GetDC(None);
        let res = capture_dc_rect(hdc_screen, rect.left, rect.top, width, height);
        ReleaseDC(None, hdc_screen);
        res
    }
}

/// Capture a rectangular screen region as a PNG image byte buffer.
pub fn capture_region_png(x: i32, y: i32, width: i32, height: i32) -> Result<Vec<u8>, String> {
    if width <= 0 || height <= 0 {
        return Err("Invalid region dimensions".to_string());
    }
    unsafe {
        let hdc_screen = GetDC(None);
        if hdc_screen.is_invalid() {
            return Err("Failed to get desktop device context".to_string());
        }
        let res = capture_dc_rect(hdc_screen, x, y, width, height);
        ReleaseDC(None, hdc_screen);
        res
    }
}

/// Capture a rectangular screen region as a base64 Data URI string.
pub fn capture_region_base64(x: i32, y: i32, width: i32, height: i32) -> Result<String, String> {
    let png = capture_region_png(x, y, width, height)?;
    Ok(png_to_data_uri(&png))
}

/// Capture full screen as a base64 Data URI string and byte length.
pub fn capture_screen_base64() -> Result<(String, usize), String> {
    let png = capture_screen_png()?;
    let len = png.len();
    Ok((png_to_data_uri(&png), len))
}

unsafe fn capture_dc_rect(hdc_src: HDC, x: i32, y: i32, width: i32, height: i32) -> Result<Vec<u8>, String> {
    let hdc_mem = CreateCompatibleDC(hdc_src);
    if hdc_mem.is_invalid() {
        return Err("Failed to create memory device context".to_string());
    }

    let hbm = CreateCompatibleBitmap(hdc_src, width, height);
    if hbm.is_invalid() {
        let _ = DeleteDC(hdc_mem);
        return Err("Failed to create compatible bitmap".to_string());
    }

    let old_bmp = SelectObject(hdc_mem, hbm);
    let ok = BitBlt(hdc_mem, 0, 0, width, height, hdc_src, x, y, SRCCOPY);
    if ok.is_err() {
        SelectObject(hdc_mem, old_bmp);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        return Err("BitBlt screen copy failed".to_string());
    }

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        ..Default::default()
    };

    let buf_len = (width * height * 4) as usize;
    let mut bgra_buf: Vec<u8> = vec![0; buf_len];

    let lines = GetDIBits(
        hdc_mem,
        hbm,
        0,
        height as u32,
        Some(bgra_buf.as_mut_ptr() as *mut _),
        &mut bmi,
        DIB_RGB_COLORS,
    );

    SelectObject(hdc_mem, old_bmp);
    let _ = DeleteObject(hbm);
    let _ = DeleteDC(hdc_mem);

    if lines == 0 {
        return Err("GetDIBits failed to read pixels".to_string());
    }

    // Convert BGRA -> RGBA in-place
    for chunk in bgra_buf.chunks_exact_mut(4) {
        chunk.swap(0, 2); // Swap B and R
        chunk[3] = 255;   // Opaque alpha
    }

    let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(width as u32, height as u32, bgra_buf)
        .ok_or_else(|| "Failed to construct ImageBuffer from pixels".to_string())?;

    // Downscale if image is huge (e.g. 4K screen) to optimize LLM upload latency & token cost
    let max_w = 1600u32;
    let final_img = if img.width() > max_w {
        let factor = max_w as f32 / img.width() as f32;
        let new_h = (img.height() as f32 * factor) as u32;
        image::imageops::resize(&img, max_w, new_h, FilterType::Triangle)
    } else {
        img
    };

    let mut png_bytes = Vec::new();
    let mut cursor = Cursor::new(&mut png_bytes);
    final_img.write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| format!("PNG encoding failed: {e}"))?;

    Ok(png_bytes)
}

/// Convert raw PNG bytes into a base64 Data URI string.
pub fn png_to_data_uri(png_bytes: &[u8]) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
    format!("data:image/png;base64,{b64}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_data_uri_formatting() {
        let dummy = b"fake_png_header_data";
        let uri = png_to_data_uri(dummy);
        assert!(uri.starts_with("data:image/png;base64,"));
    }
}
