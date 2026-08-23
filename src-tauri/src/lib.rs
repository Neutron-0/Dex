//! Dex Desktop Application Library Entrypoint

pub mod commands;
pub mod engine;
pub mod native;
pub mod state;
pub mod tools;

use tauri::{Emitter, Manager};
use engine::ExecutionRuntime;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let runtime = ExecutionRuntime::new();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(runtime)
        .setup(|app| {
            let app_handle = app.handle().clone();
            let runtime_state = app.state::<ExecutionRuntime>();
            let mut event_rx = runtime_state.subscribe();

            // Background event bridge: Rust broadcast channel -> Tauri webview event stream
            tauri::async_runtime::spawn(async move {
                while let Ok(event) = event_rx.recv().await {
                    let _ = app_handle.emit("execution:event", &event);
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::execution::start_execution,
            commands::execution::cancel_execution,
            commands::execution::approve_step,
            commands::execution::get_execution,
            commands::execution::get_execution_history,
            commands::execution::get_payload,
            commands::settings::get_app_settings,
            commands::settings::save_app_settings,
            commands::system::get_system_stats,
            commands::system::list_desktop_windows,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dex application");
}
