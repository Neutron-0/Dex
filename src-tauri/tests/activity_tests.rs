//! Automated Test Suite for Phase 5 Activity & Attention Subsystem

use dex_lib::activity::{
    ActivityDeduplicator, ActivityItem, ActivityNormalizer, ActivitySeverity, ActivityStatus,
    TimelineStore,
};
use dex_lib::attention::{
    AttentionDecision, AttentionMode, AttentionPolicy, DexAttentionState,
};
use dex_lib::engine::ExecutionEvent;

#[test]
fn test_activity_normalization_execution_events() {
    // 1. ExecutionStarted
    let e1 = ExecutionEvent::ExecutionStarted {
        execution_id: "exec-1".to_string(),
        goal: "Check system health".to_string(),
        timestamp_ms: 1000,
    };
    let a1 = ActivityNormalizer::normalize_execution_event(&e1).unwrap();
    assert_eq!(a1.status, ActivityStatus::Started);
    assert_eq!(a1.title, "Task Started: Check system health");

    // 2. ExecutionCompleted
    let e2 = ExecutionEvent::ExecutionCompleted {
        execution_id: "exec-1".to_string(),
        final_answer: "All healthy".to_string(),
        total_duration_ms: 500,
        timestamp_ms: 1500,
    };
    let a2 = ActivityNormalizer::normalize_execution_event(&e2).unwrap();
    assert_eq!(a2.status, ActivityStatus::Completed);
    assert_eq!(a2.severity, ActivitySeverity::Success);

    // 3. ExecutionFailed
    let e3 = ExecutionEvent::ExecutionFailed {
        execution_id: "exec-1".to_string(),
        error: "Network timeout".to_string(),
        timestamp_ms: 2000,
    };
    let a3 = ActivityNormalizer::normalize_execution_event(&e3).unwrap();
    assert_eq!(a3.status, ActivityStatus::Failed);
    assert_eq!(a3.severity, ActivitySeverity::Error);

    // 4. ApprovalRequested
    let e4 = ExecutionEvent::ApprovalRequested {
        execution_id: "exec-1".to_string(),
        step_id: "step-1".to_string(),
        tool_name: "write_file".to_string(),
        description: "Modifying file".to_string(),
        args_json: "{}".to_string(),
        timestamp_ms: 2500,
    };
    let a4 = ActivityNormalizer::normalize_execution_event(&e4).unwrap();
    assert_eq!(a4.status, ActivityStatus::WaitingApproval);
    assert_eq!(a4.severity, ActivitySeverity::Warning);

    // 5. Internal Step Progress (non-milestone tool) -> None
    let e5 = ExecutionEvent::ToolCompleted {
        execution_id: "exec-1".to_string(),
        step_id: "step-2".to_string(),
        tool_name: "internal_eval".to_string(),
        observation_summary: "ok".to_string(),
        payload_ref: None,
        duration_ms: 10,
        timestamp_ms: 2600,
    };
    assert!(ActivityNormalizer::normalize_execution_event(&e5).is_none());

    // 6. Milestone Step (take_screenshot) -> Some(Activity)
    let e6 = ExecutionEvent::ToolCompleted {
        execution_id: "exec-1".to_string(),
        step_id: "step-3".to_string(),
        tool_name: "take_screenshot".to_string(),
        observation_summary: "Captured 1920x1080 screen".to_string(),
        payload_ref: None,
        duration_ms: 35,
        timestamp_ms: 2700,
    };
    let a6 = ActivityNormalizer::normalize_execution_event(&e6).unwrap();
    assert_eq!(a6.title, "Milestone: take_screenshot");
}

#[test]
fn test_deduplicator_suppresses_50_duplicate_events() {
    let dedup = ActivityDeduplicator::new(3000);

    let base_item = ActivityItem {
        id: "act-1".to_string(),
        timestamp_ms: 1000,
        source: dex_lib::activity::ActivitySource::DexExecution,
        title: "Build in progress".to_string(),
        summary: "Compiling crates".to_string(),
        severity: ActivitySeverity::Info,
        status: ActivityStatus::Progress,
        correlation: dex_lib::activity::ActivityCorrelation::default(),
        occurrences: 1,
    };

    // First event passes through
    let first = dedup.process(base_item.clone());
    assert!(first.is_some());

    // Next 49 identical events in the window are suppressed
    let mut suppressed_count = 0;
    for _ in 0..49 {
        if dedup.process(base_item.clone()).is_none() {
            suppressed_count += 1;
        }
    }
    assert_eq!(suppressed_count, 49);
}

#[test]
fn test_timeline_bounded_capacity() {
    let timeline = TimelineStore::new(5);

    for i in 1..=10 {
        timeline.record(ActivityItem {
            id: format!("act-{i}"),
            timestamp_ms: i * 100,
            source: dex_lib::activity::ActivitySource::DexExecution,
            title: format!("Item {i}"),
            summary: format!("Summary {i}"),
            severity: ActivitySeverity::Info,
            status: ActivityStatus::Progress,
            correlation: dex_lib::activity::ActivityCorrelation::default(),
            occurrences: 1,
        });
    }

    let snap = timeline.get_snapshot(10);
    assert_eq!(snap.len(), 5);
    // Newest items first (10 down to 6)
    assert_eq!(snap[0].title, "Item 10");
    assert_eq!(snap[4].title, "Item 6");
}

#[test]
fn test_attention_policy_modes_and_cooldowns() {
    let policy = AttentionPolicy::new(2000);

    let completed_item = ActivityItem {
        id: "act-c1".to_string(),
        timestamp_ms: 1000,
        source: dex_lib::activity::ActivitySource::DexExecution,
        title: "Task Completed".to_string(),
        summary: "Build succeeded".to_string(),
        severity: ActivitySeverity::Success,
        status: ActivityStatus::Completed,
        correlation: dex_lib::activity::ActivityCorrelation::default(),
        occurrences: 1,
    };

    // 1. Normal Mode: first completion produces SpeechBubble
    let (d1, exp1) = policy.evaluate(&completed_item, AttentionMode::Normal, DexAttentionState::Idle);
    assert!(matches!(d1, AttentionDecision::SpeechBubble { .. }));
    assert!(!exp1.cooldown_active);

    // 2. Normal Mode within cooldown: downgrades to PetReaction
    let (d2, exp2) = policy.evaluate(&completed_item, AttentionMode::Normal, DexAttentionState::Idle);
    assert!(matches!(d2, AttentionDecision::PetReaction { .. }));
    assert!(exp2.cooldown_active);

    // 3. Do Not Disturb Mode: suppresses normal completion to ActivityOnly
    let (d3, exp3) = policy.evaluate(&completed_item, AttentionMode::DoNotDisturb, DexAttentionState::Idle);
    assert_eq!(d3, AttentionDecision::ActivityOnly);
    assert_eq!(exp3.mode_applied, AttentionMode::DoNotDisturb);

    // 4. Focused Mode: completion produces PetReaction
    let (d4, exp4) = policy.evaluate(&completed_item, AttentionMode::Focused, DexAttentionState::Idle);
    assert!(matches!(d4, AttentionDecision::PetReaction { .. }));
    assert_eq!(exp4.mode_applied, AttentionMode::Focused);
}

#[test]
fn test_approval_security_override_under_dnd() {
    let policy = AttentionPolicy::new(2000);

    let approval_item = ActivityItem {
        id: "act-appr-1".to_string(),
        timestamp_ms: 1000,
        source: dex_lib::activity::ActivitySource::DexExecution,
        title: "Approval Required: write_file".to_string(),
        summary: "Writing config.json".to_string(),
        severity: ActivitySeverity::Warning,
        status: ActivityStatus::WaitingApproval,
        correlation: dex_lib::activity::ActivityCorrelation::default(),
        occurrences: 1,
    };

    // Under DND, AttentionPolicy produces PetReaction { alert } (visual indication only)
    let (decision, explanation) = policy.evaluate(
        &approval_item,
        AttentionMode::DoNotDisturb,
        DexAttentionState::WaitingForApproval,
    );

    assert!(matches!(decision, AttentionDecision::PetReaction { expression } if expression == "alert"));
    assert!(explanation.reason.contains("Approval required"));
}
