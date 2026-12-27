//! Comprehensive Automated Test Suite for Phase 7 Privacy, Egress, Redaction & Onboarding

use dex_lib::onboarding::{EnvironmentInspector, OnboardingManager};
use dex_lib::privacy::{
    CapabilityResolver, ContextRequest, DataEgressPolicy, EgressError, FeatureFlags, PrivacyError,
    PrivacyGate, PrivacyPolicy, PurposeTag, SecretRedactor, SignalType,
};

#[test]
fn test_privacy_gate_blocks_disabled_screen_capture() {
    let gate = PrivacyGate::with_policy(PrivacyPolicy::default());

    let req = ContextRequest::new(SignalType::ScreenCapture, PurposeTag::DirectTool);
    let result = gate.check_access(&req);

    assert!(matches!(result, Err(PrivacyError::SignalNotPermitted(SignalType::ScreenCapture))));
}

#[test]
fn test_privacy_gate_allows_audio_capture_by_default() {
    let gate = PrivacyGate::with_policy(PrivacyPolicy::default());

    let req = ContextRequest::new(SignalType::AudioCapture, PurposeTag::Dictation);
    let result = gate.check_access(&req);

    assert!(result.is_ok());
}

#[test]
fn test_privacy_gate_blocks_cloud_egress_in_local_only_mode() {
    let policy = PrivacyPolicy {
        local_only_mode: true,
        allow_cloud_egress: true, // overridden by local_only_mode
        ..Default::default()
    };
    let gate = PrivacyGate::with_policy(policy);

    let req = ContextRequest::new(SignalType::CloudProviderEgress, PurposeTag::Planning);
    let result = gate.check_access(&req);

    assert!(matches!(result, Err(PrivacyError::LocalModeEgressBlocked)));
}

#[test]
fn test_privacy_gate_dynamic_policy_update() {
    let gate = PrivacyGate::with_policy(PrivacyPolicy::default());

    // Initially screen capture is blocked
    let req = ContextRequest::new(SignalType::ScreenCapture, PurposeTag::DirectTool);
    assert!(gate.check_access(&req).is_err());

    // Update policy to allow screen capture
    let mut updated = gate.get_policy();
    updated.allow_screen_capture = true;
    gate.update_policy(updated).unwrap();

    // Now screen capture is permitted
    assert!(gate.check_access(&req).is_ok());
}

#[test]
fn test_secret_redaction_engine() {
    let raw_prompt = "Here is my api key: sk-ant-api03-abcdef1234567890abcdef123456 and token: ghp_123456789012345678901234567890123456";
    assert!(SecretRedactor::contains_secrets(raw_prompt));

    let sanitized = SecretRedactor::redact(raw_prompt);
    assert!(!sanitized.contains("sk-ant-api03"));
    assert!(!sanitized.contains("ghp_123456"));
    assert!(sanitized.contains("[REDACTED_SECRET]"));
}

#[test]
fn test_data_egress_policy_blocks_cloud_in_local_mode() {
    let policy = PrivacyPolicy {
        local_only_mode: true,
        allow_cloud_egress: false,
        ..Default::default()
    };

    let payload = "User query text";
    let res = DataEgressPolicy::validate_outbound(payload, "api.openai.com", &policy);
    assert!(matches!(res, Err(EgressError::LocalOnlyBlocked(_))));
}

#[test]
fn test_data_egress_policy_allows_localhost() {
    let policy = PrivacyPolicy {
        local_only_mode: true,
        allow_cloud_egress: false,
        ..Default::default()
    };

    let payload = "User query text";
    let res = DataEgressPolicy::validate_outbound(payload, "http://localhost:11434/api/generate", &policy);
    assert!(res.is_ok());
}

#[test]
fn test_data_egress_policy_blocks_secret_payload_even_if_cloud_enabled() {
    let policy = PrivacyPolicy {
        local_only_mode: false,
        allow_cloud_egress: true,
        ..Default::default()
    };

    let secret_payload = "Bearer sk-1234567890abcdef1234567890abcdef123456";
    let res = DataEgressPolicy::validate_outbound(secret_payload, "api.anthropic.com", &policy);
    assert!(matches!(res, Err(EgressError::SecretPayloadBlocked(_))));
}

#[test]
fn test_feature_flags_safe_dependency_resolution() {
    let policy = PrivacyPolicy {
        allow_audio_capture: false, // audio capture revoked
        local_only_mode: true,
        allow_cloud_egress: false,
        ..Default::default()
    };

    let flags = FeatureFlags {
        voice_enabled: true,
        hands_free_enabled: true,
        cloud_fallback_enabled: true,
        ..Default::default()
    };

    let resolved = CapabilityResolver::resolve(&flags, &policy);
    // Since audio is revoked in policy, voice_active is false and hands_free_active is resolved to false
    assert!(!resolved.voice_active);
    assert!(!resolved.hands_free_active);
    // Cloud fallback is false due to local_only_mode
    assert!(!resolved.cloud_fallback_active);
    assert!(resolved.offline_mode_enforced);
}

#[test]
fn test_data_minimization_purpose_tagged_requests() {
    let req = ContextRequest::new(SignalType::ForegroundApp, PurposeTag::Dictation)
        .with_field("process_name")
        .with_metadata("window_class", "Chrome_WidgetWin_1");

    assert_eq!(req.signal, SignalType::ForegroundApp);
    assert_eq!(req.purpose, PurposeTag::Dictation);
    assert_eq!(req.requested_fields.len(), 1);
    assert_eq!(req.requested_fields[0], "process_name");
}

#[test]
fn test_onboarding_manager_lifecycle() {
    let manager = OnboardingManager::new();
    let _ = manager.reset_onboarding();

    let initial = manager.get_status();
    assert!(!initial.is_completed);

    manager.complete_onboarding("llama-server".to_string()).unwrap();
    let completed = manager.get_status();
    assert!(completed.is_completed);
    assert_eq!(completed.default_provider, "llama-server");

    manager.reset_onboarding().unwrap();
    let reset = manager.get_status();
    assert!(!reset.is_completed);
}

#[test]
fn test_environment_inspector_and_effective_capabilities() {
    let policy = PrivacyPolicy::default();
    let report = EnvironmentInspector::inspect(&policy);

    // Honest by default: no hotkey registration happens in the test
    // process, so the report must not claim they are registered. (The app
    // records the real outcome via record_hotkey_registration at startup.)
    assert!(!report.hotkeys_registered);
    assert!(report.effective_capabilities.local_planning_available);
    assert!(report.effective_capabilities.offline_guaranteed);
    assert!(!report.effective_capabilities.cloud_planning_available); // false because local_only_mode is true
}
