//! Automated Test Suite for Phase 8: Context Engine & Personalization

use dex_lib::context::{ContextEngine, ContextSnapshot, Win32ContextCollector};
use dex_lib::personalization::{PersonalizationManager, PersonalizationProfile};
use dex_lib::privacy::{PrivacyGate, PrivacyPolicy, PurposeTag};
use dex_lib::tools::create_default_tool_registry;
use dex_lib::voice::formatter::DictationFormatter;
use dex_lib::voice::profile::{DevCaseMode, LanguageProfile};

#[test]
fn test_context_snapshot_ttl_freshness_and_expiry() {
    let mut snapshot = ContextSnapshot::empty();
    snapshot.ttl_seconds = 2;
    assert!(snapshot.is_fresh());

    // Artificial past timestamp
    snapshot.captured_at_utc = "2020-01-01T00:00:00Z".to_string();
    assert!(!snapshot.is_fresh());
}

#[test]
fn test_context_collector_privacy_gate_blocking() {
    // Policy with window inspection disabled
    let policy = PrivacyPolicy {
        allow_window_inspection: false,
        allow_workspace_inspection: false,
        ..Default::default()
    };
    let gate = PrivacyGate::with_policy(policy);

    let snapshot = Win32ContextCollector::collect(PurposeTag::Diagnostics, &gate);
    assert!(snapshot.foreground_app.is_none());
    assert!(snapshot.window_title.is_none());
    assert!(snapshot.workspace.is_none());
}

#[test]
fn test_context_collector_privacy_gate_allowing() {
    let policy = PrivacyPolicy {
        allow_window_inspection: true,
        allow_workspace_inspection: true,
        ..Default::default()
    };
    let gate = PrivacyGate::with_policy(policy);

    let snapshot = Win32ContextCollector::collect(PurposeTag::Diagnostics, &gate);
    // When allowed, snapshot collector attempts to populate fields without panicking
    assert!(snapshot.is_fresh());
}

#[test]
fn test_personalization_app_style_mapping() {
    let manager = PersonalizationManager::with_profile(PersonalizationProfile::default());

    assert_eq!(manager.resolve_casing_for_app("code.exe"), "camel_case");
    assert_eq!(manager.resolve_casing_for_app("cursor.exe"), "camel_case");
    assert_eq!(manager.resolve_casing_for_app("windowsterminal.exe"), "snake_case");
    assert_eq!(manager.resolve_casing_for_app("powershell.exe"), "snake_case");
    assert_eq!(manager.resolve_casing_for_app("slack.exe"), "normal");
    assert_eq!(manager.resolve_casing_for_app("unknown_random_app.exe"), "normal");
}

#[test]
fn test_personalization_set_mapping_and_resolve() {
    let manager = PersonalizationManager::with_profile(PersonalizationProfile::default());

    manager.set_mapping("custom_editor.exe".to_string(), "kebab_case".to_string()).unwrap();
    assert_eq!(manager.resolve_casing_for_app("custom_editor.exe"), "kebab_case");
}

#[test]
fn test_dictation_context_aware_casing_auto() {
    let manager = PersonalizationManager::with_profile(PersonalizationProfile::default());

    let profile = LanguageProfile {
        dev_case_mode: DevCaseMode::Auto,
        remove_fillers: true,
        spoken_punctuation: true,
        auto_capitalize: true,
        language: "en".to_string(),
    };

    let raw_text = "fetch user profile from database";

    // 1. When active app is VS Code -> formatted as camelCase
    let formatted_code = DictationFormatter::format_with_context(
        raw_text,
        &profile,
        None,
        Some("code.exe"),
        Some(&manager),
    );
    assert_eq!(formatted_code, "fetchUserProfileFromDatabase");

    // 2. When active app is PowerShell -> formatted as snake_case
    let formatted_terminal = DictationFormatter::format_with_context(
        raw_text,
        &profile,
        None,
        Some("powershell.exe"),
        Some(&manager),
    );
    assert_eq!(formatted_terminal, "fetch_user_profile_from_database");

    // 3. When active app is Slack -> formatted as normal sentence
    let formatted_slack = DictationFormatter::format_with_context(
        raw_text,
        &profile,
        None,
        Some("slack.exe"),
        Some(&manager),
    );
    assert_eq!(formatted_slack, "Fetch user profile from database");
}

#[test]
fn test_context_engine_caching_and_invalidation() {
    let gate = PrivacyGate::with_policy(PrivacyPolicy::default());
    let engine = ContextEngine::new();

    let snap1 = engine.get_snapshot(PurposeTag::Diagnostics, &gate);
    let snap2 = engine.get_snapshot(PurposeTag::Diagnostics, &gate);
    assert_eq!(snap1.id, snap2.id); // Cached

    engine.invalidate();
    let snap3 = engine.get_snapshot(PurposeTag::Diagnostics, &gate);
    assert_ne!(snap1.id, snap3.id); // Freshly generated
}

#[tokio::test]
async fn test_active_context_tool_execution() {
    let reg = create_default_tool_registry();
    let tool = reg.get("get_active_context").expect("Tool should be registered");

    let out = tool.execute(serde_json::json!({})).await.unwrap();
    assert!(out.summary.contains("Active App:"));
    assert!(out.full_data.is_some());
}
