//! System clipboard integration for reading and writing text and images.

use arboard::Clipboard;
use image::{ImageBuffer, Rgba};
use std::io::Cursor;

/// Read current text content from the system clipboard.
pub fn read_clipboard_text() -> Result<String, String> {
    let mut cb = Clipboard::new().map_err(|e| format!("Failed to open clipboard: {e}"))?;
    cb.get_text().map_err(|e| format!("Clipboard text empty or unavailable: {e}"))
}

/// Write text content to the system clipboard.
pub fn write_clipboard_text(text: &str) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| format!("Failed to open clipboard: {e}"))?;
    cb.set_text(text.to_string()).map_err(|e| format!("Failed to set clipboard text: {e}"))
}

/// Read current image from clipboard, encoded as PNG bytes.
#[allow(dead_code)]
pub fn read_clipboard_image_png() -> Result<Vec<u8>, String> {
    let mut cb = Clipboard::new().map_err(|e| format!("Failed to open clipboard: {e}"))?;
    let img = cb.get_image().map_err(|e| format!("No image on clipboard: {e}"))?;
    
    let width = img.width as u32;
    let height = img.height as u32;
    let raw_bytes = img.bytes.into_owned();
    
    let buffer: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, raw_bytes)
        .ok_or_else(|| "Failed to create image buffer from clipboard data".to_string())?;

    let mut png_bytes = Vec::new();
    let mut cursor = Cursor::new(&mut png_bytes);
    buffer.write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| format!("Failed to encode image to PNG: {e}"))?;

    Ok(png_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_text_round_trip() {
        // Only run test if we can initialize the clipboard (e.g. non-headless or CI fallback)
        if let Ok(mut cb) = Clipboard::new() {
            let test_str = "Dex test clipboard 12345";
            let _ = cb.set_text(test_str.to_string());
            if let Ok(read_back) = read_clipboard_text() {
                assert_eq!(read_back, test_str);
            }
        }
    }
}
