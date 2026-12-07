//! DPI-Aware Virtual Desktop Coordinate Normalizer
//!
//! Handles multi-monitor systems with mixed scaling (4K at 150% + 1080p at 100%)
//! translating pixel bounds into Win32 virtual mouse coordinates without drift.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayMonitorInfo {
    pub id: String,
    pub is_primary: bool,
    pub scale_factor: f32,
    pub virtual_rect: (i32, i32, i32, i32), // (left, top, right, bottom)
}

pub struct DpiCoordinateNormalizer;

impl DpiCoordinateNormalizer {
    /// Normalize physical pixel coordinate (X, Y) to Win32 absolute mouse space (0..65535)
    pub fn normalize_to_virtual_screen(
        pixel_x: i32,
        pixel_y: i32,
        screen_width: i32,
        screen_height: i32,
    ) -> (i32, i32) {
        let w = if screen_width <= 0 { 1920 } else { screen_width };
        let h = if screen_height <= 0 { 1080 } else { screen_height };

        let norm_x = ((pixel_x as f64 * 65535.0) / w as f64).round() as i32;
        let norm_y = ((pixel_y as f64 * 65535.0) / h as f64).round() as i32;

        (norm_x.clamp(0, 65535), norm_y.clamp(0, 65535))
    }

    /// Normalize physical pixel coordinate across multi-monitor virtual desktop bounds (including negative coords)
    pub fn normalize_to_virtual_desktop(
        pixel_x: i32,
        pixel_y: i32,
        v_left: i32,
        v_top: i32,
        v_width: i32,
        v_height: i32,
    ) -> (i32, i32) {
        let w = if v_width <= 0 { 1920 } else { v_width };
        let h = if v_height <= 0 { 1080 } else { v_height };

        let norm_x = (((pixel_x - v_left) as f64 * 65535.0) / w as f64).round() as i32;
        let norm_y = (((pixel_y - v_top) as f64 * 65535.0) / h as f64).round() as i32;

        (norm_x.clamp(0, 65535), norm_y.clamp(0, 65535))
    }

    /// Apply monitor scale factor to physical pixel measurements
    pub fn scale_bounds(
        rect: (i32, i32, i32, i32),
        scale_factor: f32,
    ) -> (i32, i32, i32, i32) {
        let scale = if scale_factor <= 0.0 { 1.0 } else { scale_factor };
        (
            (rect.0 as f32 * scale).round() as i32,
            (rect.1 as f32 * scale).round() as i32,
            (rect.2 as f32 * scale).round() as i32,
            (rect.3 as f32 * scale).round() as i32,
        )
    }
}
