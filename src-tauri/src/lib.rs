//! Tauri v2 application setup — builder, tray, global shortcuts, command registration.

mod brain;
mod commands;
mod config;
mod os_integration;

use std::sync::Mutex;
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager,
};

/// Shared application state accessible from all Tauri commands.
pub struct AppState {
    pub settings: Mutex<config::Settings>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings = config::Settings::load();
    let first_launch = !settings.is_configured();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            settings: Mutex::new(settings),
        })
        .setup(move |app| {
            // ── System tray ──
            let open_chat =
                MenuItemBuilder::with_id("open_chat", "Open Chat").build(app)?;
            let open_settings =
                MenuItemBuilder::with_id("open_settings", "Settings").build(app)?;
            let show_hide =
                MenuItemBuilder::with_id("show_hide", "Show/Hide Pet").build(app)?;
            let sleep_wake =
                MenuItemBuilder::with_id("sleep_wake", "Sleep/Wake").build(app)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;

            let menu = MenuBuilder::new(app)
                .item(&show_hide)
                .item(&sleep_wake)
                .separator()
                .item(&open_chat)
                .item(&open_settings)
                .item(&separator)
                .item(&quit)
                .build()?;

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Dex Desk Pet")
                .icon(app.default_window_icon().cloned().unwrap())
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open_chat" => {
                        if let Some(window) = app.get_webview_window("pet") {
                            let _ = window.emit("shortcut-chat", ());
                        }
                    }
                    "open_settings" | "settings" => {
                        if let Some(window) = app.get_webview_window("pet") {
                            let _ = window.emit("shortcut-settings", ());
                        }
                    }
                    "show_hide" => {
                        if let Some(window) = app.get_webview_window("pet") {
                            let _ = window.emit("toggle-pet-visibility", ());
                        }
                    }
                    "sleep_wake" => {
                        if let Some(window) = app.get_webview_window("pet") {
                            let _ = window.emit("toggle-sleep", ());
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            // ── Global shortcuts ──
            use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};
            let settings_shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM);
            let chat_shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyT);

            app.global_shortcut().on_shortcut(
                settings_shortcut,
                |app, _shortcut, _event| {
                    if let Some(window) = app.get_webview_window("pet") {
                        let _ = window.emit("shortcut-settings", ());
                    }
                },
            )?;

            app.global_shortcut().on_shortcut(
                chat_shortcut,
                |app, _shortcut, _event| {
                    if let Some(window) = app.get_webview_window("pet") {
                        let _ = window.emit("shortcut-chat", ());
                    }
                },
            )?;

            // ── Onboarding: force settings open if not configured ──
            if first_launch {
                if let Some(window) = app.get_webview_window("pet") {
                    let _ = window.emit("force-settings", ());
                }
            }

            // ── Windows transparent-window redraw workaround ──
            // WebView2 frequently fails to paint the initial frame into a
            // transparent window (the redirection bitmap stays blank).
            // Nudging the window size after startup forces a re-composite.
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(800));
                    if let Some(win) = handle.get_webview_window("pet") {
                        let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(261, 261)));
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(260, 260)));
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_settings,
            commands::save_settings,
            commands::send_chat,
            commands::get_active_window_title,
            commands::launch_app,
            commands::kill_process,
            commands::get_pet_position,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
