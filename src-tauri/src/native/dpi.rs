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

    /// Map Holo3.1-4B normalized `[0, 1000]` coordinates on a given monitor
    /// into physical/virtual pixel coordinates `(x, y)` within `monitor.virtual_rect`.
    pub fn holo_to_monitor_pixel(
        norm_x: f64,
        norm_y: f64,
        monitor: &DisplayMonitorInfo,
    ) -> (i32, i32) {
        let (left, top, right, bottom) = monitor.virtual_rect;
        let width = (right - left).max(1);
        let height = (bottom - top).max(1);
        Self::holo_to_virtual_desktop_pixel(norm_x, norm_y, left, top, width, height)
    }

    /// Map Holo3.1-4B normalized `[0, 1000]` coordinates into virtual desktop
    /// pixel coordinates across multi-monitor bounds (including negative offsets).
    pub fn holo_to_virtual_desktop_pixel(
        norm_x: f64,
        norm_y: f64,
        v_left: i32,
        v_top: i32,
        v_width: i32,
        v_height: i32,
    ) -> (i32, i32) {
        let w = if v_width <= 0 { 1920 } else { v_width };
        let h = if v_height <= 0 { 1080 } else { v_height };
        let cx = norm_x.clamp(0.0, 1000.0) / 1000.0;
        let cy = norm_y.clamp(0.0, 1000.0) / 1000.0;
        let px = v_left + (cx * (w as f64 - 1.0)).round() as i32;
        let py = v_top + (cy * (h as f64 - 1.0)).round() as i32;
        (px, py)
    }

    /// Convert pixel coordinates `(pixel_x, pixel_y)` in a monitor/desktop rect
    /// back to Holo3.1-4B `[0, 1000]` normalized coordinates.
    pub fn pixel_to_holo(
        pixel_x: i32,
        pixel_y: i32,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
    ) -> (f64, f64) {
        let w = (width - 1).max(1) as f64;
        let h = (height - 1).max(1) as f64;
        let nx = (((pixel_x - left) as f64 / w) * 1000.0).clamp(0.0, 1000.0);
        let ny = (((pixel_y - top) as f64 / h) * 1000.0).clamp(0.0, 1000.0);
        (nx, ny)
    }

    /// Map Holo3.1-4B `[0, 1000]` coordinates captured from `monitor` directly
    /// into Win32 `0..=65535` virtual desktop coordinates.
    pub fn holo_to_win32_absolute(
        norm_x: f64,
        norm_y: f64,
        monitor: &DisplayMonitorInfo,
        v_left: i32,
        v_top: i32,
        v_width: i32,
        v_height: i32,
    ) -> (i32, i32) {
        let (px, py) = Self::holo_to_monitor_pixel(norm_x, norm_y, monitor);
        Self::normalize_to_virtual_desktop(px, py, v_left, v_top, v_width, v_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holo_coordinates_map_across_multi_monitor_and_dpi() {
        // Secondary 1080p monitor positioned to the left of primary 4K (150% DPI)
        let left_monitor = DisplayMonitorInfo {
            id: "DISPLAY2".to_string(),
            is_primary: false,
            scale_factor: 1.0,
            virtual_rect: (-1920, 0, 0, 1080),
        };
        let primary_4k = DisplayMonitorInfo {
            id: "DISPLAY1".to_string(),
            is_primary: true,
            scale_factor: 1.5,
            virtual_rect: (0, 0, 3840, 2160),
        };

        // Center of left monitor (norm 500, 500) -> (-960, 540)
        let (lx, ly) = DpiCoordinateNormalizer::holo_to_monitor_pixel(500.0, 500.0, &left_monitor);
        assert!((lx - (-960)).abs() <= 1);
        assert!((ly - 540).abs() <= 1);

        // Center of primary 4K monitor -> (1920, 1080)
        let (rx, ry) = DpiCoordinateNormalizer::holo_to_monitor_pixel(500.0, 500.0, &primary_4k);
        assert!((rx - 1920).abs() <= 1);
        assert!((ry - 1080).abs() <= 1);

        // Clamping out-of-range Holo coordinates
        let (cx, cy) = DpiCoordinateNormalizer::holo_to_monitor_pixel(-50.0, 1500.0, &primary_4k);
        assert_eq!(cx, 0);
        assert_eq!(cy, 2159);

        // Virtual desktop spans [-1920..3840) = 5760 wide, 2160 tall
        let (wx, wy) = DpiCoordinateNormalizer::holo_to_win32_absolute(
            0.0,
            0.0,
            &primary_4k,
            -1920,
            0,
            5760,
            2160,
        );
        // x=0 is 1920/5760 = 1/3 across virtual desktop -> ~21845
        assert!((wx - 21845).abs() <= 5);
        assert_eq!(wy, 0);
    }

    #[test]
    fn pixel_to_holo_roundtrips_cleanly() {
        let (nx, ny) = DpiCoordinateNormalizer::pixel_to_holo(960, 540, 0, 0, 1921, 1081);
        assert!((nx - 500.0).abs() < 0.1);
        assert!((ny - 500.0).abs() < 0.1);
    }

    #[test]
    fn holo_mapping_at_100_125_and_150_scaling_and_negative_origins() {
        for (scale, width, height) in [(1.0f32, 1920, 1080), (1.25f32, 2400, 1350), (1.5f32, 2880, 1620)] {
            let mon = DisplayMonitorInfo {
                id: format!("MON_{scale}"),
                is_primary: true,
                scale_factor: scale,
                virtual_rect: (0, 0, width, height),
            };
            let (cx, cy) = DpiCoordinateNormalizer::holo_to_monitor_pixel(500.0, 500.0, &mon);
            assert!((cx - width / 2).abs() <= 1, "scale {scale} x={cx}");
            assert!((cy - height / 2).abs() <= 1, "scale {scale} y={cy}");
        }

        // Negative origin monitor above and left of primary
        let neg_mon = DisplayMonitorInfo {
            id: "NEG".to_string(),
            is_primary: false,
            scale_factor: 1.25,
            virtual_rect: (-1920, -1080, 0, 0),
        };
        let (nx, ny) = DpiCoordinateNormalizer::holo_to_monitor_pixel(250.0, 750.0, &neg_mon);
        assert!((nx - (-1440)).abs() <= 1);
        assert!((ny - (-270)).abs() <= 1);
    }
}
