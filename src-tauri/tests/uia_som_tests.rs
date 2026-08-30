//! Unit & Integration Tests for Windows UIA, Set-of-Mark (SOM), and DPI Coordinate Mapper

use dex_lib::native::dpi::DpiCoordinateNormalizer;
use dex_lib::native::som::SomOverlayMap;
use dex_lib::native::uia::{UiControlType, UiElementInfo, UiElementRect};

#[test]
fn test_som_badge_generation_and_center_points() {
    let som = SomOverlayMap::new();

    let sample_elements = vec![
        UiElementInfo {
            id: "hwnd_100".to_string(),
            name: "Run and Debug".to_string(),
            class_name: "Button".to_string(),
            control_type: UiControlType::Button,
            bounds: UiElementRect {
                left: 100,
                top: 200,
                right: 200,
                bottom: 250,
                width: 100,
                height: 50,
            },
            is_enabled: true,
            supported_patterns: vec!["InvokePattern".to_string()],
        },
        UiElementInfo {
            id: "hwnd_101".to_string(),
            name: "Search Input".to_string(),
            class_name: "Edit".to_string(),
            control_type: UiControlType::Edit,
            bounds: UiElementRect {
                left: 300,
                top: 400,
                right: 500,
                bottom: 440,
                width: 200,
                height: 40,
            },
            is_enabled: true,
            supported_patterns: vec!["ValuePattern".to_string()],
        },
    ];

    let badges = som.generate_badges(&sample_elements);
    assert_eq!(badges.len(), 2);

    // Badge 1 validation
    let b1 = som.get_badge_target(1).unwrap();
    assert_eq!(b1.number, 1);
    assert_eq!(b1.name, "Run and Debug");
    assert_eq!(b1.center_x, 150); // 100 + 50
    assert_eq!(b1.center_y, 225); // 200 + 25

    // Badge 2 validation
    let b2 = som.get_badge_target(2).unwrap();
    assert_eq!(b2.number, 2);
    assert_eq!(b2.name, "Search Input");
    assert_eq!(b2.center_x, 400); // 300 + 100
    assert_eq!(b2.center_y, 420); // 400 + 20
}

#[test]
fn test_dpi_coordinate_normalization() {
    // Standard 1080p center
    let (nx, ny) = DpiCoordinateNormalizer::normalize_to_virtual_screen(960, 540, 1920, 1080);
    assert!((nx - 32767).abs() <= 1);
    assert!((ny - 32767).abs() <= 1);

    // 4K coordinate scaling
    let (scaled_l, scaled_t, scaled_r, scaled_b) =
        DpiCoordinateNormalizer::scale_bounds((100, 200, 300, 400), 1.5);
    assert_eq!(scaled_l, 150);
    assert_eq!(scaled_t, 300);
    assert_eq!(scaled_r, 450);
    assert_eq!(scaled_b, 600);
}
