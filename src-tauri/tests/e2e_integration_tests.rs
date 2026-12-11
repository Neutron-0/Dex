//! End-to-End Cross-Subsystem Integration Test Suite (Phase 11)
//!
//! Validates unified orchestration across:
//! - Execution Engine & Tools
//! - Voice Pipeline & Deterministic Router
//! - Activity Bus & Attention Policy
//! - Context Engine & Personalization
//! - Local Model Management
//! - Proactive Assistance & Pet Presence
//! - PrivacyGate & Data Egress Policy

use dex_lib::activity::{ActivityBus, ActivityCorrelation, ActivityItem, ActivitySeverity, ActivitySource, ActivityStatus};
use dex_lib::attention::{AttentionDecision, AttentionMode, AttentionPolicy, DexAttentionState};
use dex_lib::context::ContextSnapshot;
use dex_lib::models::ModelManager;
use dex_lib::personalization::{PersonalizationManager, PersonalizationProfile};
use dex_lib::privacy::{DataEgressPolicy, PrivacyGate, PrivacyPolicy, PurposeTag, SignalType};
use dex_lib::proactive::ProactiveEngine;
use dex_lib::tools::create_default_tool_registry;
use dex_lib::voice::formatter::DictationFormatter;
use dex_lib::voice::profile::{DevCaseMode, LanguageProfile};
use dex_lib::voice::router::{DeterministicAction, RoutingDecision, VoiceRouter};
use std::sync::Arc;

#[tokio::test]
async fn test_e2e_voice_to_activity_to_proactive_pipeline() {
    let tools = Arc::new(create_default_tool_registry());
    let bus = Arc::new(ActivityBus::new(32));
    let policy = Arc::new(AttentionPolicy::new(1000));
    let proactive = Arc::new(ProactiveEngine::with_cooldown_secs(0));

    // 1. User says deterministic command: "show system stats"
    let decision = VoiceRouter::route("show system stats");
    match decision {
        RoutingDecision::Deterministic { action, .. } => {
            assert_eq!(action, DeterministicAction::GetSystemStats);
            let output = tools.execute("get_system_stats", serde_json::json!({})).await.unwrap();
            assert!(output.summary.contains("CPU:"));

            // 2. Activity is normalized and published to ActivityBus
            let act = ActivityItem {
                id: "act_e2e_1".to_string(),
                timestamp_ms: 1000,
                source: ActivitySource::DexExecution,
                title: "System Stats".to_string(),
                summary: format!("Execution completed: {}", output.summary),
                severity: ActivitySeverity::Success,
                status: ActivityStatus::Completed,
                correlation: ActivityCorrelation::default(),
                occurrences: 1,
            };
            bus.publish(act.clone());

            // 3. Attention Policy evaluates activity
            let (attention_decision, _) = policy.evaluate(&act, AttentionMode::Normal, DexAttentionState::Idle);
            assert!(matches!(
                attention_decision,
                AttentionDecision::SpeechBubble { .. } | AttentionDecision::PetReaction { .. } | AttentionDecision::ActivityOnly
            ));

            // 4. Proactive Engine evaluates activity -> Updates Pet & Suggestion
            proactive.process_activity(&act, AttentionMode::Normal);
            let pet = proactive.get_pet_state();
            assert_eq!(pet.mood, "celebrating");
            assert!(pet.speech_bubble.is_some());

            let suggestions = proactive.get_suggestions();
            assert!(!suggestions.is_empty());
            assert_eq!(suggestions[0].title, "Review Completed Task");
        }
        _ => panic!("Expected Deterministic for 'show system stats'"),
    }
}

#[test]
fn test_e2e_context_engine_dictation_casing_pipeline() {
    let pers_manager = PersonalizationManager::with_profile(PersonalizationProfile::default());

    let profile = LanguageProfile {
        dev_case_mode: DevCaseMode::Auto,
        remove_fillers: true,
        spoken_punctuation: true,
        auto_capitalize: true,
        language: "en".to_string(),
    };

    // Scenario A: Active window is VS Code -> formatted to camelCase
    let mut snapshot_code = ContextSnapshot::empty();
    snapshot_code.foreground_app = Some(dex_lib::context::AppInfo {
        process_name: "code.exe".to_string(),
        executable_path: None,
        process_id: 1001,
        window_class: None,
        window_title: Some("main.rs - Dex".to_string()),
    });

    let raw_speech = "update user authentication token";
    let formatted_code = DictationFormatter::format_with_context(
        raw_speech,
        &profile,
        None,
        snapshot_code.foreground_app.as_ref().map(|a| a.process_name.as_str()),
        Some(&pers_manager),
    );
    assert_eq!(formatted_code, "updateUserAuthenticationToken");

    // Scenario B: Active window is Windows Terminal -> formatted to snake_case
    let mut snapshot_term = ContextSnapshot::empty();
    snapshot_term.foreground_app = Some(dex_lib::context::AppInfo {
        process_name: "windowsterminal.exe".to_string(),
        executable_path: None,
        process_id: 1002,
        window_class: None,
        window_title: Some("PowerShell".to_string()),
    });

    let formatted_term = DictationFormatter::format_with_context(
        raw_speech,
        &profile,
        None,
        snapshot_term.foreground_app.as_ref().map(|a| a.process_name.as_str()),
        Some(&pers_manager),
    );
    assert_eq!(formatted_term, "update_user_authentication_token");
}

#[test]
fn test_e2e_privacy_gate_lockdown() {
    let gate = PrivacyGate::with_policy(PrivacyPolicy::default());

    // 1. When local_only_mode is enabled, all cloud network egress is blocked at last boundary
    let local_policy = PrivacyPolicy {
        local_only_mode: true,
        ..PrivacyPolicy::default()
    };

    let egress_res = DataEgressPolicy::validate_outbound("test payload", "https://api.openai.com/v1/chat", &local_policy);
    assert!(egress_res.is_err());

    // 2. Localhost egress remains allowed
    let localhost_res = DataEgressPolicy::validate_outbound("test payload", "http://127.0.0.1:11434/api/generate", &local_policy);
    assert!(localhost_res.is_ok());

    // 3. Dynamic policy update immediately blocks signal capture
    let _ = gate.update_policy(PrivacyPolicy {
        allow_audio_capture: false,
        allow_screen_capture: false,
        allow_window_inspection: false,
        allow_clipboard_read: false,
        allow_selected_text: false,
        allow_workspace_inspection: false,
        allow_agent_observation: false,
        allow_cloud_egress: false,
        allow_telemetry: false,
        local_only_mode: true,
        allow_bridge_actuation: false,
        max_egress_sensitivity: dex_lib::privacy::DataSensitivity::Public,
        retention_days: 0,
    });

    let audio_check = gate.check_access(&dex_lib::privacy::ContextRequest::new(SignalType::AudioCapture, PurposeTag::Dictation));
    assert!(audio_check.is_err());

    let screen_check = gate.check_access(&dex_lib::privacy::ContextRequest::new(SignalType::ScreenCapture, PurposeTag::DirectTool));
    assert!(screen_check.is_err());
}

#[tokio::test]
async fn test_e2e_model_manager_warmup_and_switching() {
    let temp_dir = std::env::temp_dir().join(format!("dex_e2e_models_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let _ = std::fs::create_dir_all(&temp_dir);

    // Create a local dummy model binary for deterministic offline testing
    let model_file = temp_dir.join("ggml-base.en.bin");
    let _ = std::fs::write(&model_file, vec![0u8; 1024 * 1024]);

    let manager = Arc::new(ModelManager::with_models_dir(temp_dir.clone()));

    // 1. Set as active model
    let switch_res = manager.set_active_model("whisper-base-en-ggml");
    assert!(switch_res.is_ok(), "Switching to installed model should succeed: {:?}", switch_res.err());

    // 2. Warm up model
    let warmup_res = manager.warmup_model("whisper-base-en-ggml");
    assert!(warmup_res.is_ok());
    assert!(warmup_res.unwrap().contains("successfully warmed up"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}
