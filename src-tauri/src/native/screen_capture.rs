//! Win32 GDI Screen Capture

use base64::Engine;
use image::{ImageBuffer, Rgba};
use std::io::Cursor;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    HBITMAP, HDC, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, GetWindowRect, SM_CXSCREEN, SM_CXVIRTUALSCREEN,
    SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

pub fn capture_screen_base64() -> Result<(String, usize), String> {
    let (x, y, width, height) = unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw > 0 && vh > 0 {
            (vx, vy, vw, vh)
        } else {
            (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
        }
    };
    capture_region_base64(x, y, width, height)
}

pub fn capture_region_jpeg_base64(x: i32, y: i32, width: i32, height: i32) -> Result<(String, usize), String> {
    if width <= 0 || height <= 0 {
        return Err("Invalid screenshot dimensions".into());
    }
    // Cap total pixels so width*height*4 allocations stay bounded and
    // i32-overlap-free even for absurd virtual-screen rects.
    if (width as i64).saturating_mul(height as i64) > 64_000_000 {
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

        let mut rgb_bytes = Vec::with_capacity((width * height * 3) as usize);
        for chunk in raw_bytes.as_chunks::<4>().0 {
            rgb_bytes.push(chunk[2]); // R (from BGR)
            rgb_bytes.push(chunk[1]); // G
            rgb_bytes.push(chunk[0]); // B
        }

        let img: ImageBuffer<image::Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_raw(width as u32, height as u32, rgb_bytes)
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
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut rect = RECT::default();
        if !hwnd.0.is_null() && GetWindowRect(hwnd, &mut rect).is_ok() {
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            if width > 50 && height > 50 {
                let (b64, len) = capture_region_jpeg_base64(rect.left, rect.top, width, height)?;
                return Ok((b64, len, rect.left, rect.top, width, height));
            }
        }
    }

    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let (b64, len) = capture_region_jpeg_base64(0, 0, screen_w, screen_h)?;
    Ok((b64, len, 0, 0, screen_w, screen_h))
}

pub fn capture_region_base64(x: i32, y: i32, width: i32, height: i32) -> Result<(String, usize), String> {
    if width <= 0 || height <= 0 {
        return Err("Invalid screenshot dimensions".into());
    }
    // Cap total pixels so width*height*4 allocations stay bounded and
    // i32-overlap-free even for absurd virtual-screen rects.
    if (width as i64).saturating_mul(height as i64) > 64_000_000 {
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
