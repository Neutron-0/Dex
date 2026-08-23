//! dex-pet — self-contained native desktop pet built on eframe/egui.
//!
//! Renders a transparent, always-on-top, animated purple shadow wisp (the
//! "Null Wisp") on a native Win32 window. No WebView2, no dev server, no node
//! — double-click and it works.

#![windows_subsystem = "windows"]

mod agent;
mod ai;
mod app;
mod audio;
mod clipboard;
mod command;
mod context;
mod dictation;
mod discovery;
mod files;
mod hotkey;
mod icons;
mod log;
mod memory;
mod os;
mod pet;
mod plugin;
mod proactive;
mod providers;
mod screen;
mod settings;
mod system;
mod theme;
mod tray;
mod tts;
mod ui;
mod voice;
mod web;
mod workspace;

fn main() -> eframe::Result {
    // Only one Dex at a time: a second launch (e.g. auto-start + manual
    // double-click) exits immediately instead of spawning a duplicate pet.
    let _instance = match crate::os::acquire_single_instance() {
        Some(guard) => guard,
        None => {
            crate::log::log("dex-pet is already running — exiting.");
            return Ok(());
        }
    };

    // Background AI requests run on a Tokio runtime; `.enter()` makes
    // `tokio::spawn` usable from the egui (UI) thread without blocking it.
    let _runtime = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
    let _enter = _runtime.enter();

    // System tray — created on the main thread; winit's loop pumps its messages.
    let tray = crate::tray::build();

    // Size the pet window to the pet itself (pet_size + margins) instead of a
    // fixed 260px box full of dead transparent space.
    let pet_size = crate::settings::load_settings().pet_size;
    let pet_win = pet_size + 2.0 * crate::app::PET_WINDOW_MARGIN;

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Dex Pet")
            .with_inner_size([pet_win, pet_win])
            .with_min_inner_size([100.0, 100.0])
            .with_decorations(false) // frameless
            .with_transparent(true) // transparent background
            .with_always_on_top() // float above other windows
            .with_resizable(false)
            .with_taskbar(false),
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "dex-pet",
        native_options,
        Box::new(move |cc| {
            // Global theme on the root context (child viewports re-apply it).
            crate::theme::apply(&cc.egui_ctx);

            let app = app::DexPetApp::new(tray);
            Ok(Box::new(app))
        }),
    )
}
