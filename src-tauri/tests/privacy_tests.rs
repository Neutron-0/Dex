//! Automated Test Suite for Phase 7 Privacy, Onboarding & Security Hardening

use dex_lib::onboarding::{EnvironmentInspector, OnboardingManager};
use dex_lib::privacy::{ContextRequest, PrivacyError, PrivacyGate, PrivacyPolicy, PurposeTag, SignalType};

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
fn test_onboarding_manager_lifecycle() {
    let temp_file = std::env::temp_dir().join(format!("dex_test_onboarding_{}.json", uuid::Uuid::new_v4()));
    let manager = OnboardingManager::new();

    let initial = manager.get_status();
    assert!(!initial.is_completed);

    manager.complete_onboarding("ollama".to_string()).unwrap();
    let completed = manager.get_status();
    assert!(completed.is_completed);
    assert_eq!(completed.default_provider, "ollama");

    manager.reset_onboarding().unwrap();
    let reset = manager.get_status();
    assert!(!reset.is_completed);

    let _ = std::fs::remove_file(temp_file);
}

#[test]
fn test_environment_inspector_non_panicking() {
    let report = EnvironmentInspector::inspect();
    assert!(report.hotkeys_registered);
    assert_eq!(report.active_provider, "offline-vosk-react");
}
