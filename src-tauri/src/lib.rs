//! Dex Desktop Application Library Entrypoint

pub mod activity;
pub mod agents;
pub mod attention;
pub mod commands;
pub mod context;
pub mod engine;
pub mod models;
pub mod native;
pub mod onboarding;
pub mod personalization;
pub mod privacy;
pub mod proactive;
pub mod state;
pub mod tools;
pub mod voice;

use activity::{ActivityBus, ActivityDeduplicator, ActivityNormalizer, TimelineStore};
use agents::AgentMonitor;
use attention::{AttentionDecision, AttentionDiagnostics, AttentionPolicy};
use commands::voice::VoicePipelineHandle;
use context::ContextEngine;
use engine::ExecutionRuntime;
use models::ModelManager;
use onboarding::OnboardingManager;
use personalization::PersonalizationManager;
use privacy::PrivacyGate;
use proactive::ProactiveEngine;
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

    // Privacy & Onboarding Subsystems
    let privacy_gate = Arc::new(PrivacyGate::new());
    let onboarding_manager = Arc::new(OnboardingManager::new());

    // Model Management Subsystem
    let model_manager = Arc::new(ModelManager::new());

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

    // Default Vosk offline ASR engine
    let model_dir = PathBuf::from("models/vosk-model-small-en-us-0.15");
    let vosk_engine = Arc::new(VoskEngine::new(model_dir));
    let (mut voice_pipeline, mut voice_rx) = VoicePipeline::new(vosk_engine, -45.0, 600);
    voice_pipeline.set_runtime(runtime_arc);

    let voice_handle = Arc::new(Mutex::new(voice_pipeline));
    let voice_state = VoicePipelineHandle(voice_handle.clone());

    let timeline_state = timeline_store.clone();
    let diagnostics_state = diagnostics.clone();
    let agent_monitor_state = agent_monitor.clone();
    let privacy_state = privacy_gate.clone();
    let onboarding_state = onboarding_manager.clone();
    let context_state = context_engine.clone();
    let personalization_state = personalization_manager.clone();
    let model_state = model_manager.clone();
    let proactive_state = proactive_engine.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(runtime)
        .manage(voice_state)
        .manage(timeline_state)
        .manage(diagnostics_state)
        .manage(agent_monitor_state)
        .manage(privacy_state)
        .manage(onboarding_state)
        .manage(context_state)
        .manage(personalization_state)
        .manage(model_state)
        .manage(proactive_state)
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let runtime_state = app.state::<ExecutionRuntime>();
            let mut exec_rx = runtime_state.subscribe();

            let app_bus = activity_bus.clone();
            let app_timeline = timeline_store.clone();
            let app_dedup = deduplicator.clone();
            let app_policy = attention_policy.clone();
            let app_diag = diagnostics.clone();
            let app_proactive = proactive_engine.clone();

            // Background event bridge: Rust broadcast channels -> Tauri webview event streams
            tauri::async_runtime::spawn(async move {
                while let Ok(event) = exec_rx.recv().await {
                    // 1. Emit direct execution event to Graph and Chat
                    let _ = app_handle.emit("execution:event", &event);

                    // 2. Normalize to user-facing milestone Activity
                    if let Some(item) = ActivityNormalizer::normalize_execution_event(&event) {
                        // 3. Deduplicate rapid identical events
                        if let Some(deduped) = app_dedup.process(item) {
                            // 4. Record to Bounded Timeline Store
                            app_timeline.record(deduped.clone());
                            app_bus.publish(deduped.clone());

                            // 5. Evaluate Attention Policy
                            let snap = app_diag.get_snapshot();
                            let (decision, explanation) = app_policy.evaluate(
                                &deduped,
                                snap.current_mode,
                                snap.current_state,
                            );

                            let was_suppressed = matches!(decision, AttentionDecision::ActivityOnly);
                            app_diag.record_decision(explanation, was_suppressed);

                            // 6. Evaluate Proactive Suggestions & Pet Reaction
                            app_proactive.process_activity(&deduped, snap.current_mode);

                            // 7. Emit Activity, Attention, and Pet state IPC events
                            let _ = app_handle.emit("activity:event", &deduped);
                            let _ = app_handle.emit("attention:decision", &decision);
                            let _ = app_handle.emit("pet:state", &app_proactive.get_pet_state());
                        }
                    }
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
                while let Ok(item) = bus_rx.recv().await {
                    bus_timeline.record(item.clone());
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
                }
            });

            // Background ticker for External Agent Observation (every 3 seconds)
            let monitor_handle = agent_monitor.clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(3));
                loop {
                    interval.tick().await;
                    let mut guard = monitor_handle.lock().await;
                    guard.poll_once();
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
            commands::voice::start_continuous_listening,
            commands::voice::stop_continuous_listening,
            commands::voice::stop_dictation,
            commands::voice::cancel_dictation,
            commands::voice::get_voice_state,
            commands::voice::get_dictionary,
            commands::voice::add_dictionary_term,
            commands::voice::remove_dictionary_term,
            commands::voice::get_language_profile,
            commands::voice::update_language_profile,
            commands::activity::get_timeline_snapshot,
            commands::activity::clear_timeline,
            commands::attention::get_attention_diagnostics,
            commands::attention::set_attention_mode,
            commands::agents::get_agent_sessions,
            commands::agents::detect_agent_installations,
            commands::privacy::get_privacy_policy,
            commands::privacy::update_privacy_policy,
            commands::privacy::check_signal_access,
            commands::privacy::resolve_feature_flags,
            commands::privacy::validate_egress_payload,
            commands::onboarding::get_onboarding_status,
            commands::onboarding::complete_onboarding,
            commands::onboarding::get_environment_report,
            commands::onboarding::reset_onboarding,
            commands::context::get_context_snapshot,
            commands::context::invalidate_context,
            commands::personalization::get_personalization_profile,
            commands::personalization::update_personalization_profile,
            commands::personalization::set_app_style_mapping,
            commands::models::list_models,
            commands::models::get_model_status,
            commands::models::set_active_model,
            commands::models::warmup_model,
            commands::models::download_model,
            commands::models::cancel_model_download,
            commands::proactive::get_proactive_suggestions,
            commands::proactive::dismiss_suggestion,
            commands::proactive::accept_suggestion,
            commands::proactive::get_pet_state,
            commands::proactive::set_pet_mood,
            commands::proactive::set_pet_speech_bubble,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dex application");
}
