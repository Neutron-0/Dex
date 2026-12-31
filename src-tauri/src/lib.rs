//! Dex Desktop Application Library Entrypoint

pub mod activity;
pub mod agents;
pub mod approval;
pub mod attention;
pub mod cancel;
pub mod capture;
pub mod cli;
pub mod collaboration;
pub mod commands;
pub mod computer_use;
pub mod context;
pub mod downloads;
pub mod engine;
pub mod llama_server;
pub mod logging;
pub mod mcp;
pub mod mcp_server;
pub mod meetings;
pub mod native;
pub mod onboarding;
pub mod personalization;
pub mod privacy;
pub mod proactive;
pub mod scheduler;
pub mod state;
pub mod skills;
pub mod storage;
pub mod telegram;
pub mod terminal;
pub mod tools;
pub mod utils;
pub mod voice;

use activity::{ActivityBus, ActivityDeduplicator, ActivityNormalizer, TimelineStore};
use agents::AgentMonitor;
use attention::{AttentionDecision, AttentionDiagnostics, AttentionPolicy, DexAttentionState};
use commands::skills::SkillManagerHandle;
use commands::voice::{NativeTtsHandle, VoicePipelineHandle};
use context::ContextEngine;
use engine::ExecutionRuntime;
use onboarding::OnboardingManager;
use personalization::PersonalizationManager;
use privacy::PrivacyGate;
use proactive::ProactiveEngine;
use skills::SkillManager;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tokio::sync::Mutex;
use voice::asr::VoskEngine;
use voice::VoicePipeline;

/// Run one iteration of a background loop, converting a panic into a log
/// line instead of killing the loop task. Long-lived bridges/tickers
/// (event fan-out, VAD silence polling, agent monitor) must survive a
/// single bad event/iteration — a dead bridge silently freezes the UI
/// event stream while the app keeps running.
async fn supervised<Fut: std::future::Future<Output = ()>>(what: &'static str, fut: Fut) {
    use futures_util::FutureExt as _;
    if std::panic::AssertUnwindSafe(fut).catch_unwind().await.is_err() {
        log::error!(target: "supervisor", "{what} panicked; continuing loop");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log_path = logging::init();
    log::info!(
        target: "app",
        "Dex v{} starting (pid {}, {} {}) — logs: {}",
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        log_path.display()
    );

    let runtime = ExecutionRuntime::new();
    let runtime_arc = Arc::new(runtime.clone());

    // Privacy & Onboarding Subsystems (shared process-wide PrivacyGate so UI toggles take effect immediately)
    let privacy_gate = PrivacyGate::shared().clone();
    let onboarding_manager = Arc::new(OnboardingManager::new());

    // Context & Personalization Subsystems
    let context_engine = Arc::new(ContextEngine::new());
    let personalization_manager = Arc::new(PersonalizationManager::new());

    // Proactive Assistance Subsystem
    let proactive_engine = Arc::new(ProactiveEngine::new());

    // Activity & Attention Subsystems
    let activity_bus = Arc::new(ActivityBus::new(256));
    let timeline_store = Arc::new(TimelineStore::new(500));
    let deduplicator = Arc::new(ActivityDeduplicator::new(3000));
    let attention_policy = Arc::new(AttentionPolicy::new(5000));
    let diagnostics = Arc::new(AttentionDiagnostics::new(50));

    // External Agent Monitor Subsystem
    let agent_monitor = Arc::new(Mutex::new(AgentMonitor::new(activity_bus.clone())));

        // 1. Offline Vosk engine (resolve across repo-relative, %APPDATA%, and %LOCALAPPDATA%)
        let model_dir = [
            PathBuf::from("models/vosk-model-small-en-us-0.15"),
            dirs::data_dir()
                .map(|d| d.join("Dex").join("models").join("vosk-model-small-en-us-0.15"))
                .unwrap_or_default(),
            dirs::data_local_dir()
                .map(|d| d.join("Dex").join("models").join("vosk-model-small-en-us-0.15"))
                .unwrap_or_default(),
        ]
        .into_iter()
        .find(|p| p.exists() && p.join("am").exists())
        .unwrap_or_else(|| PathBuf::from("models/vosk-model-small-en-us-0.15"));
        let asr_engine = Arc::new(VoskEngine::new(model_dir));
    let (mut voice_pipeline, mut voice_rx) = VoicePipeline::new(asr_engine, -45.0, 600);
    // Restore saved dictation formatting preferences (language profile).
    // VoicePipeline::new stays default-initialized so tests remain hermetic;
    // only the real app setup reads the user's persisted profile.
    voice_pipeline.profile = crate::voice::LanguageProfile::load();
    voice_pipeline.set_runtime(runtime_arc.clone());

    let (cancel_flag, state_arc) = voice_pipeline.cancel_handles();
    let voice_handle = Arc::new(Mutex::new(voice_pipeline));
    let voice_state_arc = state_arc.clone();
    let voice_state = VoicePipelineHandle(voice_handle.clone(), cancel_flag, state_arc);

    let timeline_state = timeline_store.clone();
    let diagnostics_state = diagnostics.clone();
    let agent_monitor_state = agent_monitor.clone();
    let privacy_state = privacy_gate.clone();
    let onboarding_state = onboarding_manager.clone();
    let context_state = context_engine.clone();
    let personalization_state = personalization_manager.clone();
    let proactive_state = proactive_engine.clone();
    let skill_manager = SkillManager::shared().clone();
    let skill_manager_state = SkillManagerHandle(skill_manager.clone());
    let native_tts = Arc::new(voice::NativeTtsEngine::new());
    let native_tts_state = NativeTtsHandle(native_tts);

    // Native Local REST & Event Bridge Server (127.0.0.1:32123)
    let bridge_server = crate::native::local_bridge::LocalBridgeServer::new(runtime_arc.clone());
    bridge_server.start();

    tauri::Builder::default()
        // Must be the first plugin: a second launch (double-click, shortcut,
        // autostart race) forwards to the running instance instead of
        // spawning a duplicate pet, tray icon, and global hotkey handler.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Second launch: bring the existing instance forward.
            log::info!(target: "app", "second launch detected; focusing running instance");
            crate::native::app_windows::show_main_window(app);
            if app.get_webview_window("widget").is_some() {
                let _ = crate::native::pet_window::show_pet_window(app);
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(runtime)
        .manage(voice_state)
        .manage(native_tts_state)
        .manage(timeline_state)
        .manage(diagnostics_state)
        .manage(agent_monitor_state)
        .manage(privacy_state)
        .manage(onboarding_state)
        .manage(context_state)
        .manage(personalization_state)
        .manage(proactive_state)
        .manage(skill_manager_state)
        .setup(move |app| {
            let app_handle = app.handle().clone();
            if let Ok(info) = crate::native::pet_window::init_pet_window(&app_handle) {
                log::info!(
                    target: "pet",
                    "pet window initialized: visible={} pos=({}, {}) size={}x{}",
                    info.visible, info.x, info.y, info.width, info.height
                );
            }
            // Re-assert pet visibility/topmost once the Win32 message loop & WebView2 controller are live
            let delayed_pet_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(450)).await;
                let h = delayed_pet_handle.clone();
                let _ = delayed_pet_handle.run_on_main_thread(move || {
                    let _ = crate::native::pet_window::show_pet_window(&h);
                });
            });
            crate::native::overlay_events::init_app_handle(app_handle.clone());
            // Keep the pet reachable across monitor hot-plug / resolution and
            // projection changes (WM_DISPLAYCHANGE is not fully surfaced by
            // Tauri, so work areas are polled once every 5 s).
            crate::native::pet_window::spawn_topology_watchdog(app_handle.clone());
            let runtime_state = app.state::<ExecutionRuntime>();
            let mut exec_rx = runtime_state.subscribe();

            let app_bus = activity_bus.clone();
            let app_dedup = deduplicator.clone();

            // Background event bridge: Rust broadcast channels -> Tauri webview event streams.
            // Execution-originated activities are normalized + deduplicated here and
            // published to the activity bus; the bus bridge below owns timeline,
            // attention policy, proactive processing and IPC emission. (This block
            // previously did all of that itself AND published — every activity was
            // processed and emitted twice.)
            tauri::async_runtime::spawn(async move {
                loop {
                    let event = match exec_rx.recv().await {
                        Ok(ev) => ev,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                            log::warn!(target: "events", "execution event bridge lagged by {n}, dropping backlog");
                            continue;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    };
                    // 1. Emit direct execution event to Graph and Chat
                    let _ = app_handle.emit("execution:event", &event);

                    // 2. Normalize + dedup + publish, supervised so one bad
                    // event cannot kill the bridge loop.
                    supervised("execution-event processing", async {
                        if let Some(item) = ActivityNormalizer::normalize_execution_event(&event) {
                            if let Some(deduped) = app_dedup.process(item) {
                                app_bus.publish(deduped);
                            }
                        }
                    })
                    .await;
                }
            });

            // Bridge activities published from external agent monitor or other subsystems
            let app_handle_act = app.handle().clone();
            let mut bus_rx = activity_bus.subscribe();
            let bus_timeline = timeline_store.clone();
            let bus_policy = attention_policy.clone();
            let bus_diag = diagnostics.clone();
            let bus_proactive = proactive_engine.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let item = match bus_rx.recv().await {
                        Ok(item) => item,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                            log::warn!(target: "events", "activity bus bridge lagged by {n}, dropping backlog");
                            continue;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    };
                    supervised("activity-bus processing", async {
                        bus_timeline.record(item.clone());
                        // Wire the previously-dead DexAttentionState: derive it
                        // from the activity lifecycle so policy evaluation sees
                        // Executing/WaitingForApproval/Error instead of always Idle.
                        bus_diag.set_state(match item.status {
                            crate::activity::ActivityStatus::Started
                            | crate::activity::ActivityStatus::Progress => DexAttentionState::Executing,
                            crate::activity::ActivityStatus::WaitingApproval => {
                                DexAttentionState::WaitingForApproval
                            }
                            crate::activity::ActivityStatus::Failed => DexAttentionState::Error,
                            _ => DexAttentionState::Idle,
                        });
                        let snap = bus_diag.get_snapshot();
                        let (decision, explanation) = bus_policy.evaluate(
                            &item,
                            snap.current_mode,
                            snap.current_state,
                        );
                        let was_suppressed = matches!(decision, AttentionDecision::ActivityOnly);
                        bus_diag.record_decision(explanation, was_suppressed);
                        bus_proactive.process_activity(&item, snap.current_mode);

                        let _ = app_handle_act.emit("activity:event", &item);
                        let _ = app_handle_act.emit("attention:decision", &decision);
                        let _ = app_handle_act.emit("pet:state", &bus_proactive.get_pet_state());
                        let _ = app_handle_act.emit("proactive:suggestions", &bus_proactive.get_suggestions());
                    })
                    .await;
                }
            });

            // Background ticker for External Agent Observation (every 3 seconds)
            let monitor_handle = agent_monitor.clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(3));
                loop {
                    interval.tick().await;
                    let monitor = monitor_handle.clone();
                    // Process enumeration and log-tail reads are blocking syscalls.
                    // Run them on the blocking pool so a slow tick (busy machine,
                    // stalled log file) cannot starve the async workers that serve
                    // IPC, and so a panic surfaces as a JoinError instead of
                    // killing the ticker.
                    if tokio::task::spawn_blocking(move || {
                        let mut guard = monitor.blocking_lock();
                        guard.poll_once();
                    })
                    .await
                    .is_err()
                    {
                        log::error!(target: "supervisor", "agent monitor poll panicked; continuing");
                    }
                }
            });

            let app_handle_voice = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    match voice_rx.recv().await {
                        Ok(event) => {
                            let state_label = match &event {
                                crate::voice::events::VoiceEvent::RecordingStarted { .. } => Some("Listening"),
                                crate::voice::events::VoiceEvent::AssistantActionStarted { .. } => Some("Acting"),
                                crate::voice::events::VoiceEvent::AssistantActionCompleted { .. }
                                | crate::voice::events::VoiceEvent::Cancelled { .. }
                                | crate::voice::events::VoiceEvent::Error { .. } => Some("Idle"),
                                _ => None,
                            };
                            if let Some(lbl) = state_label {
                                let _ = app_handle_voice.emit("assistant:state", lbl);
                            }
                            let _ = app_handle_voice.emit("voice:event", &event);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                            log::warn!(target: "events", "voice event bridge lagged by {n}, dropping backlog");
                            continue;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });

            // Background ticker for Toggle-mode VAD silence detection.
            // Adaptive cadence: 40 ms only while a session is actually
            // listening; 500 ms otherwise so an idle Dex parks the CPU
            // (important on laptops/low-end machines).
            let voice_ticker_handle = voice_handle.clone();
            let voice_ticker_state = voice_state_arc.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let is_listening_state = {
                        let st = voice_ticker_state
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        *st == crate::voice::events::VoiceState::Listening
                    };
                    if !is_listening_state {
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                        continue;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
                    let should_stop = {
                        let mut guard = voice_ticker_handle.lock().await;
                        if !guard.is_listening() {
                            false
                        } else {
                            // A panicking poll must not kill the VAD ticker.
                            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                guard.poll_toggle_silence()
                            })) {
                                Ok(v) => v,
                                Err(_) => {
                                    log::error!(target: "supervisor", "voice silence poll panicked; continuing");
                                    false
                                }
                            }
                        }
                    };
                    if should_stop {
                        let ticker_clone = voice_ticker_handle.clone();
                        tauri::async_runtime::spawn(async move {
                            // Supervised: a panic while processing the stop
                            // (ASR/inject) must not silently lose the turn
                            // without a trace.
                            supervised("voice stop processing", async move {
                                // Split-phase stop: claim briefly, process
                                // lock-free, fold back briefly.
                                let ctx_opt = {
                                    let mut guard = ticker_clone.lock().await;
                                    guard.begin_stop().ok().flatten()
                                };
                                if let Some(mut ctx) = ctx_opt {
                                    let _ = ctx.process().await;
                                    let mut guard = ticker_clone.lock().await;
                                    guard.finish_stop(ctx);
                                }
                            })
                            .await;
                        });
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                }
            });

            // 1. Setup System Tray
            let show_widget_i = MenuItem::with_id(app, "show_widget", "Show Assistant Widget", true, None::<&str>)?;
            let show_dashboard_i = MenuItem::with_id(app, "show_dashboard", "Open Full Dashboard", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit Dex", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_widget_i, &show_dashboard_i, &quit_i])?;

            let tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "quit" => {
                            app.exit(0);
                        }
                        "show_widget" => {
                            let _ = crate::native::pet_window::show_pet_window(app);
                        }
                        "show_dashboard" => {
                            crate::native::app_windows::show_main_window(app);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        // Reuse the pet toggle helper: it unminimizes,
                        // reasserts topmost, and does NOT steal keyboard
                        // focus the way a raw show()+set_focus() did.
                        let app = tray.app_handle();
                        match crate::native::pet_window::toggle_pet_window(app) {
                            Ok(_) => {}
                            Err(e) => log::warn!(target: "tray", "pet toggle from tray failed: {e}"),
                        }
                    }
                });

            let tray_result = if let Some(icon) = app.default_window_icon() {
                tray_builder.icon(icon.clone()).build(app)
            } else {
                tray_builder.build(app)
            };
            if let Err(e) = tray_result {
                // A missing tray icon also removes the only visible quit
                // path (the dashboard close button hides instead) — log
                // loudly instead of swallowing the build failure.
                log::error!(target: "tray", "failed to build tray icon: {e}");
            }

            if let Some(overlay_win) = app.get_webview_window("overlay") {
                let _ = overlay_win.set_ignore_cursor_events(true);
            }

            // Auto-display dashboard if first-run / onboarding not yet completed
            if !onboarding_manager.get_status().is_completed {
                crate::native::app_windows::show_main_window(app.handle());
            }

            // 2. Register Global Hotkeys (Hold/Toggle Dictation, Paste Last, Command Mode, Escape Cancel, Assistant, Dashboard)
            let app_handle_f8 = app.handle().clone();
            let app_handle_f9 = app.handle().clone();
            let app_handle_dashboard = app.handle().clone();
            let startup_settings = crate::state::settings::load_settings();

            let mut f8_ok = false;
            let mut dictation_keys: Vec<String> = Vec::new();
            if !startup_settings.voice_hotkey.trim().is_empty() {
                dictation_keys.push(startup_settings.voice_hotkey.clone());
            }
            for fallback in ["F8", "Alt+V"] {
                if !dictation_keys.iter().any(|k| k.eq_ignore_ascii_case(fallback)) {
                    dictation_keys.push(fallback.to_string());
                }
            }
            for key in &dictation_keys {
                if let Ok(sc) = key.parse::<Shortcut>() {
                    let handle = app_handle_f8.clone();
                    match app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                        let s = crate::state::settings::load_settings();
                        let is_hold = !s.dictation_trigger_mode.eq_ignore_ascii_case("toggle");
                        let h = handle.clone();
                        match event.state {
                            ShortcutState::Pressed => {
                                let _ = h.emit("hotkey:trigger", "dictation");
                                if is_hold {
                                    tauri::async_runtime::spawn(async move {
                                        let voice_state = h.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                                        let mut pipeline = voice_state.0.lock().await;
                                        let _ = pipeline.start_session(
                                            crate::voice::events::DictationMode::PushToTalk,
                                            crate::voice::events::VoiceSessionType::Dictation,
                                        );
                                    });
                                }
                            }
                            ShortcutState::Released => {
                                if is_hold {
                                    tauri::async_runtime::spawn(async move {
                                        use futures_util::FutureExt;
                                        let voice_state = h.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                                        let ctx_opt = {
                                            let mut pipeline = voice_state.0.lock().await;
                                            pipeline.begin_stop().ok().flatten()
                                        };
                                        if let Some(mut ctx) = ctx_opt {
                                            let sid = ctx.session_id().to_string();
                                            match std::panic::AssertUnwindSafe(ctx.process()).catch_unwind().await {
                                                Ok(_) => {
                                                    let mut pipeline = voice_state.0.lock().await;
                                                    pipeline.finish_stop(ctx);
                                                }
                                                Err(panic) => {
                                                    let msg = panic
                                                        .downcast_ref::<&str>()
                                                        .map(|s| s.to_string())
                                                        .or_else(|| panic.downcast_ref::<String>().cloned())
                                                        .unwrap_or_else(|| "unknown panic".to_string());
                                                    let mut pipeline = voice_state.0.lock().await;
                                                    pipeline.fail_stop_panic(&sid, format!("Dictation panicked: {msg}"));
                                                }
                                            }
                                        }
                                    });
                                }
                            }
                        }
                    }) {
                        Ok(()) => f8_ok = true,
                        Err(e) => log::warn!(target: "hotkeys", "failed to register dictation hotkey {key}: {e}"),
                    }
                }
            }

            // Paste last dictation shortcut (default Ctrl+Alt+V)
            let paste_last_key = if startup_settings.paste_last_hotkey.trim().is_empty() {
                "Ctrl+Alt+V".to_string()
            } else {
                startup_settings.paste_last_hotkey.clone()
            };
            if let Ok(sc) = paste_last_key.parse::<Shortcut>() {
                let handle = app.handle().clone();
                if let Err(e) = app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let h = handle.clone();
                        tauri::async_runtime::spawn(async move {
                            let voice_state = h.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                            let pipeline = voice_state.0.lock().await;
                            if let Err(err) = pipeline.paste_last_dictation() {
                                log::warn!(target: "voice", "paste_last_dictation hotkey failed: {err}");
                            }
                        });
                    }
                }) {
                    log::warn!(target: "hotkeys", "failed to register paste-last hotkey {paste_last_key}: {e}");
                }
            }

            // Command mode shortcut (default Ctrl+Alt+C): hold -> select & speak -> replace
            let cmd_key = if startup_settings.command_mode_hotkey.trim().is_empty() {
                "Ctrl+Alt+C".to_string()
            } else {
                startup_settings.command_mode_hotkey.clone()
            };
            if let Ok(sc) = cmd_key.parse::<Shortcut>() {
                let handle = app.handle().clone();
                if let Err(e) = app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                    let h = handle.clone();
                    match event.state {
                        ShortcutState::Pressed => {
                            tauri::async_runtime::spawn(async move {
                                let voice_state = h.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                                let mut pipeline = voice_state.0.lock().await;
                                if let Err(err) = pipeline.start_session(
                                    crate::voice::events::DictationMode::PushToTalk,
                                    crate::voice::events::VoiceSessionType::Command,
                                ) {
                                    log::warn!(target: "voice", "command mode start failed: {err}");
                                }
                            });
                        }
                        ShortcutState::Released => {
                            tauri::async_runtime::spawn(async move {
                                use futures_util::FutureExt;
                                let voice_state = h.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                                let ctx_opt = {
                                    let mut pipeline = voice_state.0.lock().await;
                                    pipeline.begin_stop().ok().flatten()
                                };
                                if let Some(mut ctx) = ctx_opt {
                                    let sid = ctx.session_id().to_string();
                                    match std::panic::AssertUnwindSafe(ctx.process()).catch_unwind().await {
                                        Ok(_) => {
                                            let mut pipeline = voice_state.0.lock().await;
                                            pipeline.finish_stop(ctx);
                                        }
                                        Err(panic) => {
                                            let msg = panic
                                                .downcast_ref::<&str>()
                                                .map(|s| s.to_string())
                                                .or_else(|| panic.downcast_ref::<String>().cloned())
                                                .unwrap_or_else(|| "unknown panic".to_string());
                                            let mut pipeline = voice_state.0.lock().await;
                                            pipeline.fail_stop_panic(&sid, format!("Command mode panicked: {msg}"));
                                        }
                                    }
                                }
                            });
                        }
                    }
                }) {
                    log::warn!(target: "hotkeys", "failed to register command-mode hotkey {cmd_key}: {e}");
                }
            }

            // Dynamic Escape capture: registered ONLY while a voice session is active
            // (Listening / Transcribing / Routing) so Escape is never stolen from other apps.
            {
                let esc_app = app.handle().clone();
                let esc_state = voice_state_arc.clone();
                tauri::async_runtime::spawn(async move {
                    let Ok(esc_sc) = "Escape".parse::<Shortcut>() else {
                        return;
                    };
                    let mut registered = false;
                    loop {
                        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                        let active = esc_state
                            .lock()
                            .map(|s| {
                                matches!(
                                    *s,
                                    crate::voice::events::VoiceState::Listening
                                        | crate::voice::events::VoiceState::Transcribing
                                        | crate::voice::events::VoiceState::Routing
                                )
                            })
                            .unwrap_or(false);
                        if active && !registered {
                            let h = esc_app.clone();
                            match esc_app.global_shortcut().on_shortcut(esc_sc, move |_app, _shortcut, event| {
                                if event.state == ShortcutState::Pressed {
                                    let hh = h.clone();
                                    let voice_state = hh.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                                    voice_state.1.store(true, std::sync::atomic::Ordering::SeqCst);
                                    tauri::async_runtime::spawn(async move {
                                        if let Ok(mut pipeline) = voice_state.0.try_lock() {
                                            pipeline.cancel_session();
                                        }
                                    });
                                }
                            }) {
                                Ok(()) => registered = true,
                                Err(e) => log::warn!(target: "hotkeys", "failed to register dynamic Escape: {e}"),
                            }
                        } else if !active && registered {
                            let _ = esc_app.global_shortcut().unregister(esc_sc);
                            registered = false;
                        }
                    }
                });
            }

            let mut f9_ok = false;
            for key in &["F9", "Alt+A", "Ctrl+Shift+A"] {
                if let Ok(sc) = key.parse::<Shortcut>() {
                    let handle = app_handle_f9.clone();
                    match app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                        if event.state == ShortcutState::Pressed {
                            let _ = handle.emit("hotkey:trigger", "assistant");
                        }
                    }) {
                        Ok(()) => f9_ok = true,
                        Err(e) => log::warn!(target: "hotkeys", "failed to register assistant hotkey {key}: {e}"),
                    }
                }
            }

            let mut dashboard_ok = false;
            if let Ok(sc) = "Ctrl+Shift+D".parse::<Shortcut>() {
                let handle = app_handle_dashboard.clone();
                match app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        // Creates the dashboard on first press, then toggles it.
                        crate::native::app_windows::toggle_main_window(&handle);
                    }
                }) {
                    Ok(()) => dashboard_ok = true,
                    Err(e) => log::warn!(target: "hotkeys", "failed to register dashboard hotkey: {e}"),
                }
            }

            // Summon bar global shortcut (separate always-on-top window).
            // Try Ctrl+Shift+Space first (avoids Windows Alt+Space window menu
            // and PowerToys Run / Raycast conflicts), falling back to Alt+Space.
            for summon_key in ["Ctrl+Shift+Space", "Alt+Space"] {
                if let Ok(sc) = summon_key.parse::<Shortcut>() {
                    let handle = app.handle().clone();
                    match app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                        if event.state == ShortcutState::Pressed {
                            crate::native::app_windows::toggle_summon_window(&handle);
                        }
                    }) {
                        Ok(()) => {
                            log::info!(target: "hotkeys", "registered summon bar hotkey {summon_key}");
                            break;
                        }
                        Err(e) => log::warn!(target: "hotkeys", "summon hotkey {summon_key} conflicted or failed: {e}"),
                    }
                }
            }
            // Diagnostics must reflect the real registration outcome.
            crate::onboarding::diagnostics::record_hotkey_registration(
                f8_ok && f9_ok && dashboard_ok,
            );

            // 3. Register wake-word mute hotkey (default Ctrl+Shift+M)
            let mute_key = {
                let s = crate::state::settings::load_settings();
                if s.wake_word_mute_hotkey.trim().is_empty() {
                    "Ctrl+Shift+M".to_string()
                } else {
                    s.wake_word_mute_hotkey
                }
            };
            if let Ok(sc) = mute_key.parse::<Shortcut>() {
                let handle = app.handle().clone();
                let _ = app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let voice_state = handle.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                        let h = handle.clone();
                        tauri::async_runtime::spawn(async move {
                            let pipeline = voice_state.0.lock().await;
                            let muted = pipeline.toggle_wake_word_mute();
                            let _ = h.emit("voice:wake-mute-toggled", muted);
                        });
                    }
                });
            }

            // 4. Background scheduler ticker (checks due scheduled tasks every 30s)
            {
                let sched_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                        let Some(db) = crate::storage::Database::shared() else {
                            continue;
                        };
                        let now = chrono::Utc::now().timestamp_millis().max(0) as u64;
                        let due = crate::scheduler::take_due_tasks_in(&db, now);
                        if !due.is_empty() {
                            let runtime = sched_handle
                                .state::<crate::engine::ExecutionRuntime>()
                                .inner()
                                .clone();
                            for task in due {
                                let _ = runtime.start_execution(task.goal).await;
                            }
                        }
                    }
                });
            }

            // 5. Bind TTS to shared WakeWordEngine + auto-start/health-check llama-server
            {
                let tts_state = app.state::<commands::voice::NativeTtsHandle>().inner().clone();
                let voice_for_bind = app.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                tauri::async_runtime::spawn(async move {
                    {
                        let p = voice_for_bind.0.lock().await;
                        tts_state.0.bind_wake_word(p.wake_word.clone());
                    }

                    // Auto-start local Holo3.1-4B llama-server on launch if configured
                    let initial_settings = crate::state::settings::load_settings();
                    if !initial_settings.llama_model_path.trim().is_empty() {
                        if let Err(err) = crate::llama_server::LlamaServerManager::shared()
                            .start(&initial_settings)
                            .await
                        {
                            log::error!(target: "llama_server", "Auto-start failed: {err}");
                            let _ = tts_state
                                .0
                                .speak(
                                    "Local Holo model server could not start. Please check your model path in Settings.",
                                    None,
                                    None,
                                    None,
                                )
                                .await;
                        }
                    }

                    // Periodic health-check & crash-restart with exponential backoff (2s, 4s, 8s)
                    let mut consecutive_crashes = 0u32;
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                        let s = crate::state::settings::load_settings();
                        if s.llama_model_path.trim().is_empty() {
                            continue;
                        }
                        let mgr = crate::llama_server::LlamaServerManager::shared();
                        let healthy = crate::llama_server::LlamaServerManager::health_check(s.llama_port)
                            .await
                            .unwrap_or(false);
                        if healthy {
                            consecutive_crashes = 0;
                            continue;
                        }
                        if !mgr.is_child_running() && consecutive_crashes < 3 {
                            let backoff_secs = 2u64 << consecutive_crashes;
                            consecutive_crashes += 1;
                            log::warn!(
                                target: "llama_server",
                                "llama-server unhealthy; restarting in {backoff_secs}s (attempt {consecutive_crashes}/3)"
                            );
                            tokio::time::sleep(std::time::Duration::from_secs(backoff_secs)).await;
                            if let Err(e) = mgr.restart(&s).await {
                                log::error!(target: "llama_server", "Restart failed: {e}");
                                if consecutive_crashes >= 3 {
                                    let _ = tts_state
                                        .0
                                        .speak(
                                            "Local Holo model server crashed and could not restart.",
                                            None,
                                            None,
                                            None,
                                        )
                                        .await;
                                }
                            }
                        }
                    }
                });
            }

            // 6. Continuous low-CPU wake-word listener loop ("Hey Dex" + "stop" barge-in)
            {
                let wake_app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let mut mic_fail_streak: u32 = 0;
                    loop {
                        let sleep_ms = if mic_fail_streak == 0 {
                            120
                        } else {
                            (500u64 << mic_fail_streak.min(5)).min(10_000)
                        };
                        tokio::time::sleep(std::time::Duration::from_millis(sleep_ms)).await;
                        let settings = crate::state::settings::load_settings();
                        let voice_state = wake_app.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                        let tts_state = wake_app.state::<commands::voice::NativeTtsHandle>().inner().clone();
                        let rt_state = wake_app.state::<ExecutionRuntime>().inner().clone();

                        if !settings.wake_word_enabled || settings.wake_word_muted {
                            mic_fail_streak = 0;
                            let mut guard = voice_state.0.lock().await;
                            guard.stop_wake_listener();
                            guard.parakeet.set_idle_unload_secs(
                                (settings.parakeet_idle_unload_secs > 0)
                                    .then_some(settings.parakeet_idle_unload_secs),
                            );
                            guard.parakeet.maybe_unload_if_idle();
                            continue;
                        }

                        let detected = {
                            let mut guard = voice_state.0.lock().await;
                            if guard.get_state() == crate::voice::events::VoiceState::Listening {
                                guard.stop_wake_listener();
                                mic_fail_streak = 0;
                                None
                            } else if let Err(e) = guard.ensure_wake_listener_started() {
                                mic_fail_streak = mic_fail_streak.saturating_add(1);
                                if mic_fail_streak == 1 || mic_fail_streak.is_multiple_of(10) {
                                    log::warn!(target: "voice", "wake listener start failed (streak {mic_fail_streak}): {e}");
                                }
                                None
                            } else {
                                mic_fail_streak = 0;
                                guard.poll_wake_listener()
                            }
                        };

                        let Some(kw) = detected else {
                            continue;
                        };

                        if kw == "stop" {
                            tts_state.0.stop().await;
                            let _ = rt_state.cancel_all_active().await;
                            let mut guard = voice_state.0.lock().await;
                            guard.barge_in_stop();
                            let _ = wake_app.emit("assistant:state", "Idle");
                        } else if kw == "hey dex" {
                            {
                                let mut guard = voice_state.0.lock().await;
                                guard.stop_wake_listener();
                            }
                            let _ = wake_app.emit("assistant:state", "Listening");
                            let _ = tts_state.0.speak("Yes?", None, None, None).await;
                            let mut guard = voice_state.0.lock().await;
                            if let Err(err) = guard.start_session(
                                crate::voice::events::DictationMode::Toggle,
                                crate::voice::events::VoiceSessionType::Assistant,
                            ) {
                                log::warn!(target: "voice", "wake-word session start failed: {err}");
                                let _ = wake_app.emit(
                                    "voice:event",
                                    crate::voice::events::VoiceEvent::Error {
                                        session_id: None,
                                        error: err,
                                    },
                                );
                            }
                        }
                    }
                });
            }

            // 7. Global kill switch hotkey (Ctrl+Shift+K) stops everything immediately
            if let Ok(sc) = "Ctrl+Shift+K".parse::<Shortcut>() {
                let kill_app = app.handle().clone();
                if let Err(e) = app.global_shortcut().on_shortcut(sc, move |_app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let h = kill_app.clone();
                        tauri::async_runtime::spawn(async move {
                            crate::approval::record_action_log("KILL_SWITCH: Ctrl+Shift+K pressed");
                            let tts_state = h.state::<commands::voice::NativeTtsHandle>().inner().clone();
                            let rt_state = h.state::<ExecutionRuntime>().inner().clone();
                            let voice_state = h.state::<commands::voice::VoicePipelineHandle>().inner().clone();
                            tts_state.0.stop().await;
                            let _ = rt_state.cancel_all_active().await;
                            let mut guard = voice_state.0.lock().await;
                            guard.barge_in_stop();
                            let _ = h.emit("assistant:state", "Idle");
                        });
                    }
                }) {
                    log::error!(target: "hotkeys", "failed to register kill switch Ctrl+Shift+K: {e}");
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            match (window.label(), event) {
                ("main", tauri::WindowEvent::CloseRequested { api, .. }) => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                ("widget", tauri::WindowEvent::ScaleFactorChanged { scale_factor, .. }) => {
                    // Moving the pet between monitors with different DPI can
                    // leave it partly outside the new work area; re-clamp.
                    log::info!(target: "pet", "pet scale factor changed to {scale_factor}");
                    crate::native::pet_window::reclamp_pet_window(window.app_handle());
                }
                ("widget", tauri::WindowEvent::Moved(pos)) => {
                    // Throttle persistence: window-move events fire per pixel
                    // during drags; writing SQLite at that rate causes jank.
                    static LAST_PET_SAVE_MS: std::sync::atomic::AtomicI64 =
                        std::sync::atomic::AtomicI64::new(0);
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or(0);
                    let last = LAST_PET_SAVE_MS.load(std::sync::atomic::Ordering::Relaxed);
                    if now_ms - last >= 500 {
                        LAST_PET_SAVE_MS.store(now_ms, std::sync::atomic::Ordering::Relaxed);
                        crate::native::pet_window::save_pet_position(pos.x, pos.y);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::execution::start_execution,
            commands::execution::start_execution_dry_run,
            commands::execution::cancel_execution,
            commands::execution::pause_execution,
            commands::execution::resume_execution,
            commands::execution::approve_step,
            commands::execution::get_action_log,
            commands::execution::get_pending_approvals,
            commands::execution::kill_switch_stop,
            commands::execution::get_execution,
            commands::execution::get_execution_history,
            commands::execution::get_payload,
            commands::conversations::list_conversations,
            commands::conversations::create_conversation,
            commands::conversations::get_conversation,
            commands::conversations::rename_conversation,
            commands::conversations::pin_conversation,
            commands::conversations::archive_conversation,
            commands::conversations::delete_conversation,
            commands::conversations::upsert_conversation_message,
            commands::bridge_tokens::get_bridge_token_status,
            commands::bridge_tokens::generate_bridge_token,
            commands::bridge_tokens::revoke_bridge_token,
            commands::memory_ipc::get_memories,
            commands::memory_ipc::remember_memory,
            commands::memory_ipc::forget_memory,
            commands::memory_ipc::clear_memories,
            commands::scheduler::list_scheduled_tasks,
            commands::scheduler::create_scheduled_task,
            commands::scheduler::delete_scheduled_task,
            commands::scheduler::toggle_scheduled_task,
            commands::scheduler::list_routines,
            commands::scheduler::save_routine,
            commands::scheduler::delete_routine,
            commands::scheduler::run_routine,
            commands::settings::get_app_settings,
            commands::settings::save_app_settings,
            commands::settings::test_llm_connection,
            commands::settings::llama_server_status,
            commands::settings::start_llama_server,
            commands::settings::stop_llama_server,
            commands::settings::restart_llama_server,
            commands::settings::list_mcp_tools,
            commands::settings::check_hotkey_conflicts,
            commands::system::get_system_stats,
            commands::system::list_desktop_windows,
            commands::system::show_main_window,
            commands::system::hide_pet_window,
            commands::system::pet_drag_start,
            commands::system::pet_drag_end,
            commands::system::pet_window_geometry,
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
            commands::voice::speak_native_tts,
            commands::voice::tts_status,
            commands::voice::stop_native_tts,
            commands::voice::list_native_voices,
            commands::voice::get_wake_word_status,
            commands::voice::toggle_wake_word_mute,
            commands::voice::barge_in_stop,
            commands::voice::get_parakeet_status,
            commands::voice::download_parakeet_model,
            commands::voice::cancel_parakeet_download,
            commands::voice::unload_parakeet_model,
            commands::voice::get_cleanup_model_status,
            commands::voice::download_cleanup_model,
            commands::voice::cancel_cleanup_download,
            commands::voice::paste_last_dictation,
            commands::voice::search_dictation_history,
            commands::voice::clear_dictation_history,
            commands::voice::set_dictation_history_retention,
            commands::voice::list_dictation_snippets,
            commands::voice::add_dictation_snippet,
            commands::voice::remove_dictation_snippet,
            commands::voice::list_dictation_replacements,
            commands::voice::add_dictation_replacement,
            commands::voice::remove_dictation_replacement,
            commands::voice::list_audio_input_devices,
            commands::voice::list_speech_models,
            commands::voice::import_custom_asr_model,
            commands::voice::switch_speech_model,
            commands::voice::get_output_pipeline,
            commands::voice::save_output_pipeline,
            commands::capture::get_screenshot_history,
            commands::capture::set_screenshot_history_enabled,
            commands::capture::delete_screenshot_history_item,
            commands::capture::clear_screenshot_history,
            commands::capture::capture_screenshot,
            commands::capture::save_edited_screenshot,
            commands::capture::ocr_screen_region,
            commands::capture::get_screen_recording_status,
            commands::capture::start_screen_recording,
            commands::capture::stop_screen_recording,
            commands::capture::save_annotation_package,
            commands::meetings::get_meeting_status,
            commands::meetings::start_meeting_recording,
            commands::meetings::stop_meeting_recording,
            commands::meetings::list_meetings,
            commands::meetings::delete_meeting,
            commands::meetings::update_meeting_notes,
            commands::meetings::transcribe_media_file,
            commands::activity::get_timeline_snapshot,
            commands::activity::clear_timeline,
            commands::attention::get_attention_diagnostics,
            commands::attention::set_attention_mode,
            commands::agents::get_agent_sessions,
            commands::agents::detect_agent_installations,
            commands::privacy::get_privacy_policy,
            commands::privacy::update_privacy_policy,
            commands::privacy::resolve_feature_flags,
            commands::privacy::export_user_data,
            commands::privacy::delete_user_data,
            commands::onboarding::get_onboarding_status,
            commands::onboarding::complete_onboarding,
            commands::onboarding::get_environment_report,
            commands::onboarding::reset_onboarding,
            commands::onboarding::run_preflight,
            commands::onboarding::get_log_directory,
            commands::onboarding::open_log_directory,
            commands::onboarding::detect_local_paths,
            commands::context::get_context_snapshot,
            commands::context::invalidate_context,
            commands::personalization::get_personalization_profile,
            commands::personalization::update_personalization_profile,
            commands::personalization::set_app_style_mapping,
            commands::proactive::get_proactive_suggestions,
            commands::proactive::dismiss_suggestion,
            commands::proactive::accept_suggestion,
            commands::proactive::get_pet_state,
            commands::proactive::set_pet_mood,
            commands::proactive::set_pet_speech_bubble,
            commands::skills::list_skills,
            commands::skills::read_skill_code,
            commands::skills::execute_skill,
            commands::skills::learn_new_skill,
            commands::skills::self_engineer_skill,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Dex application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                crate::llama_server::LlamaServerManager::shared().stop();
                crate::mcp::McpSessionManager::shared().close_all();
                // Timeline writes are debounced; flush the pending entries so
                // the last minutes of activity survive the shutdown.
                let timeline = app_handle.state::<Arc<TimelineStore>>();
                if let Err(e) = timeline.flush() {
                    log::warn!(target: "activity", "final timeline flush on exit failed: {e}");
                }
            }
        });
}
