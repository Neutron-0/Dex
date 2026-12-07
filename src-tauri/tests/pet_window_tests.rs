use dex_lib::native::pet_window::{
    clamp_position_to_monitors, compute_default_pet_position, WorkArea,
};

#[test]
fn test_default_pet_position_bottom_right_within_work_area() {
    // 1920x1080 display with 40px Windows taskbar at bottom
    let wa = WorkArea {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    let (x, y) = compute_default_pet_position(wa, 325, 400, 24);
    assert_eq!(x, 1920 - 325 - 24); // 1571
    assert_eq!(y, 1040 - 400 - 24); // 616
    assert!(x >= wa.left && x + 325 <= wa.right);
    assert!(y >= wa.top && y + 400 <= wa.bottom);

    // Tiny work area fallback clamps to top-left without going negative
    let tiny = WorkArea {
        left: 0,
        top: 0,
        right: 200,
        bottom: 200,
    };
    let (tx, ty) = compute_default_pet_position(tiny, 325, 400, 24);
    assert_eq!((tx, ty), (0, 0));
}

#[test]
fn test_multi_monitor_clamping_and_offscreen_recovery() {
    let primary = WorkArea {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    let secondary_left = WorkArea {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1080,
    };
    let monitors = vec![primary, secondary_left];

    // Valid position on primary monitor is preserved
    assert_eq!(
        clamp_position_to_monitors(1200, 500, 325, 400, &monitors),
        (1200, 500)
    );

    // Valid position on secondary left monitor (negative X) is preserved
    assert_eq!(
        clamp_position_to_monitors(-500, 300, 325, 400, &monitors),
        (-500, 300)
    );

    // Off-screen position (e.g. disconnected right monitor at X=3500) recovers to primary bottom-right
    let recovered = clamp_position_to_monitors(3500, 200, 325, 400, &monitors);
    assert_eq!(recovered, compute_default_pet_position(primary, 325, 400, 24));

    // Barely-visible corner (< 64px overlap) also recovers to primary bottom-right
    let bare = clamp_position_to_monitors(1900, 1020, 325, 400, &monitors);
    assert_eq!(bare, compute_default_pet_position(primary, 325, 400, 24));
}
