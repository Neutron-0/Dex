//! Automated Test Suite for Phase 10: Proactive Assistance & Pet Presence

use dex_lib::activity::{ActivityCorrelation, ActivityItem, ActivitySeverity, ActivitySource, ActivityStatus};
use dex_lib::attention::AttentionMode;
use dex_lib::proactive::{ProactiveEngine, SuggestionSource, SuggestionUrgency};

#[test]
fn test_proactive_suggestion_generation_on_activity() {
    let engine = ProactiveEngine::with_cooldown_secs(0); // 0s cooldown for test

    let item = ActivityItem {
        id: "act_1".to_string(),
        timestamp_ms: 1000,
        source: ActivitySource::DexExecution,
        title: "Execution".to_string(),
        summary: "Execution completed successfully".to_string(),
        severity: ActivitySeverity::Success,
        status: ActivityStatus::Completed,
        correlation: ActivityCorrelation::default(),
        occurrences: 1,
    };

    engine.process_activity(&item, AttentionMode::Normal);

    let suggestions = engine.get_suggestions();
    assert!(!suggestions.is_empty());
    assert_eq!(suggestions[0].source, SuggestionSource::Execution);
    assert_eq!(suggestions[0].urgency, SuggestionUrgency::Low);
    assert!(suggestions[0].action_goal.is_some());
}

#[test]
fn test_proactive_cooldown_suppression() {
    let engine = ProactiveEngine::with_cooldown_secs(60); // 60s cooldown

    let item = ActivityItem {
        id: "act_1".to_string(),
        timestamp_ms: 1000,
        source: ActivitySource::DexExecution,
        title: "Execution".to_string(),
        summary: "Execution completed successfully".to_string(),
        severity: ActivitySeverity::Success,
        status: ActivityStatus::Completed,
        correlation: ActivityCorrelation::default(),
        occurrences: 1,
    };

    // First trigger
    engine.process_activity(&item, AttentionMode::Normal);
    assert_eq!(engine.get_suggestions().len(), 1);

    // Immediate second trigger (should be suppressed by cooldown)
    engine.process_activity(&item, AttentionMode::Normal);
    assert_eq!(engine.get_suggestions().len(), 1);
}

#[test]
fn test_proactive_dnd_attention_suppression() {
    let engine = ProactiveEngine::with_cooldown_secs(0);

    let item = ActivityItem {
        id: "act_1".to_string(),
        timestamp_ms: 1000,
        source: ActivitySource::DexExecution,
        title: "Execution".to_string(),
        summary: "Execution completed successfully".to_string(),
        severity: ActivitySeverity::Success,
        status: ActivityStatus::Completed,
        correlation: ActivityCorrelation::default(),
        occurrences: 1,
    };

    // Under Do Not Disturb, suggestions are suppressed
    engine.process_activity(&item, AttentionMode::DoNotDisturb);
    assert!(engine.get_suggestions().is_empty());
}

#[test]
fn test_pet_mood_transitions_on_milestones() {
    let engine = ProactiveEngine::new();

    // 1. Task Completed -> Celebrating
    let complete_item = ActivityItem {
        id: "act_1".to_string(),
        timestamp_ms: 1000,
        source: ActivitySource::DexExecution,
        title: "Execution".to_string(),
        summary: "Task finished".to_string(),
        severity: ActivitySeverity::Success,
        status: ActivityStatus::Completed,
        correlation: ActivityCorrelation::default(),
        occurrences: 1,
    };
    engine.process_activity(&complete_item, AttentionMode::Normal);
    let pet = engine.get_pet_state();
    assert_eq!(pet.mood, "celebrating");
    assert!(pet.speech_bubble.is_some());

    // 2. Approval Requested -> Alert
    let approval_item = ActivityItem {
        id: "act_2".to_string(),
        timestamp_ms: 2000,
        source: ActivitySource::DexExecution,
        title: "Security".to_string(),
        summary: "Approval requested for step".to_string(),
        severity: ActivitySeverity::Warning,
        status: ActivityStatus::WaitingApproval,
        correlation: ActivityCorrelation::default(),
        occurrences: 1,
    };
    engine.process_activity(&approval_item, AttentionMode::Normal);
    let pet2 = engine.get_pet_state();
    assert_eq!(pet2.mood, "alert");

    // 3. Execution Failed -> Thinking
    let error_item = ActivityItem {
        id: "act_3".to_string(),
        timestamp_ms: 3000,
        source: ActivitySource::DexExecution,
        title: "Error".to_string(),
        summary: "Step execution failed with error".to_string(),
        severity: ActivitySeverity::Error,
        status: ActivityStatus::Failed,
        correlation: ActivityCorrelation::default(),
        occurrences: 1,
    };
    engine.process_activity(&error_item, AttentionMode::Normal);
    let pet3 = engine.get_pet_state();
    assert_eq!(pet3.mood, "thinking");
}

#[test]
fn test_suggestion_dismissal_and_expiry() {
    let engine = ProactiveEngine::with_cooldown_secs(0);

    let item = ActivityItem {
        id: "act_1".to_string(),
        timestamp_ms: 1000,
        source: ActivitySource::System,
        title: "Agent".to_string(),
        summary: "Cursor is waiting for user prompt".to_string(),
        severity: ActivitySeverity::Info,
        status: ActivityStatus::Progress,
        correlation: ActivityCorrelation::default(),
        occurrences: 1,
    };

    engine.process_activity(&item, AttentionMode::Normal);
    let suggestions = engine.get_suggestions();
    assert_eq!(suggestions.len(), 1);

    let dismissed = engine.dismiss_suggestion(&suggestions[0].id);
    assert!(dismissed);
    assert!(engine.get_suggestions().is_empty());
}
