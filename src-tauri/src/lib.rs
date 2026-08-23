//! Dex Desktop Application Library Entrypoint

pub mod commands;
pub mod engine;
pub mod native;
pub mod state;
pub mod tools;
pub mod voice;

use commands::voice::VoicePipelineHandle;
use engine::ExecutionRuntime;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Emitter, Manager};
use tokio::sync::Mutex;
use voice::asr::vosk::VoskEngine;
use voice::VoicePipeline;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let runtime = ExecutionRuntime::new();
    let runtime_arc = Arc::new(runtime.clone());

    // Default Vosk offline ASR engine
    let model_dir = PathBuf::from("models/vosk-model-small-en-us-0.15");
    let vosk_engine = Arc::new(VoskEngine::new(model_dir));
    let (mut voice_pipeline, mut voice_rx) = VoicePipeline::new(vosk_engine, -45.0, 600);
    voice_pipeline.set_runtime(runtime_arc);

    let voice_handle = Arc::new(Mutex::new(voice_pipeline));
    let voice_state = VoicePipelineHandle(voice_handle.clone());

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(runtime)
        .manage(voice_state)
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let runtime_state = app.state::<ExecutionRuntime>();
            let mut exec_rx = runtime_state.subscribe();

            // Background event bridge: Rust broadcast channels -> Tauri webview event streams
            tauri::async_runtime::spawn(async move {
                while let Ok(event) = exec_rx.recv().await {
                    let _ = app_handle.emit("execution:event", &event);
                }
            });

            let app_handle_voice = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(event) = voice_rx.recv().await {
                    let _ = app_handle_voice.emit("voice:event", &event);
                }
            });

            // Background ticker for Toggle-mode VAD silence detection
            let voice_ticker_handle = voice_handle.clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_millis(40));
                loop {
                    interval.tick().await;
                    let should_stop = {
                        let mut guard = voice_ticker_handle.lock().await;
                        guard.poll_toggle_silence()
                    };
                    if should_stop {
                        let mut guard = voice_ticker_handle.lock().await;
                        let _ = guard.stop_session().await;
                    }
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
            commands::voice::start_dictation,
            commands::voice::start_assistant,
            commands::voice::stop_dictation,
            commands::voice::cancel_dictation,
            commands::voice::get_voice_state,
            commands::voice::get_dictionary,
            commands::voice::add_dictionary_term,
            commands::voice::remove_dictionary_term,
            commands::voice::get_language_profile,
            commands::voice::update_language_profile,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dex application");
}
