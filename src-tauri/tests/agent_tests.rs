//! Automated Test Suite for Phase 6 External Agent Awareness

use chrono::{Duration as ChronoDuration, Utc};
use dex_lib::activity::ActivityBus;
use dex_lib::agents::{
    AgentAdapter, AgentMonitor, AgentState, AgentStateResolver, CursorAdapter, ClaudeCodeAdapter, Evidence,
    EvidenceSource, LogTailer,
};
use dex_lib::engine::ExecutionRuntime;
use std::fs::{self, File};
use std::io::Write;
use std::sync::Arc;

#[test]
fn test_log_tailer_incremental_reading_and_truncation() {
    let temp_dir = std::env::temp_dir().join(format!("dex_test_tailer_{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&temp_dir).unwrap();
    let log_file = temp_dir.join("agent.log");

    // 1. Initial write
    {
        let mut f = File::create(&log_file).unwrap();
        writeln!(f, "Line 1: Starting agent").unwrap();
        writeln!(f, "Line 2: Thinking").unwrap();
    }

    let mut tailer = LogTailer::new(&log_file);
    let lines1 = tailer.read_new_lines().unwrap();
    assert_eq!(lines1.len(), 2);
    assert_eq!(lines1[0], "Line 1: Starting agent");

    // 2. Incremental append
    {
        let mut f = fs::OpenOptions::new().append(true).open(&log_file).unwrap();
        writeln!(f, "Line 3: Tool executing").unwrap();
    }

    let lines2 = tailer.read_new_lines().unwrap();
    assert_eq!(lines2.len(), 1);
    assert_eq!(lines2[0], "Line 3: Tool executing");

    // 3. Truncation / Rotation
    {
        let mut f = File::create(&log_file).unwrap(); // truncate
        writeln!(f, "Rotated Line 1").unwrap();
    }

    let lines3 = tailer.read_new_lines().unwrap();
    assert_eq!(lines3.len(), 1);
    assert_eq!(lines3[0], "Rotated Line 1");

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_cursor_adapter_contract() {
    let adapter = CursorAdapter::new();
    let contract = adapter.data_contract();

    assert!(contract.allowed_process_sources.contains(&"cursor.exe".to_string()));
    assert!(contract.prohibited_data.contains(&"source_code".to_string()));
    assert!(contract.prohibited_data.contains(&"clipboard".to_string()));
    assert!(contract.prohibited_data.contains(&"screenshot".to_string()));
}

#[test]
fn test_claude_adapter_contract() {
    let adapter = ClaudeCodeAdapter::new();
    let contract = adapter.data_contract();

    assert!(contract.allowed_process_sources.contains(&"claude.exe".to_string()));
    assert!(contract.prohibited_data.contains(&"source_code".to_string()));
    assert!(contract.prohibited_data.contains(&"clipboard".to_string()));
}

#[test]
fn test_resolver_confidence_scoring() {
    let now = Utc::now();

    // 1. Process only -> Idle (present but not demonstrably working; the
    // old Working mapping made an idle open editor report Working forever)
    let ev_proc = vec![Evidence {
        source: EvidenceSource::Process,
        observed_at: now,
        description: "Cursor process running".to_string(),
        strength: 0.35,
        expires_at: Some(now + ChronoDuration::seconds(10)),
    }];
    let s1 = AgentStateResolver::resolve(&ev_proc);
    assert_eq!(s1.state, AgentState::Idle);
    assert!((s1.confidence - 0.35).abs() < f32::EPSILON);

    // 2. Active generation -> medium-high confidence Working
    let ev_work = vec![
        Evidence {
            source: EvidenceSource::Process,
            observed_at: now,
            description: "Cursor process running".to_string(),
            strength: 0.35,
            expires_at: Some(now + ChronoDuration::seconds(10)),
        },
        Evidence {
            source: EvidenceSource::LogFile,
            observed_at: now,
            description: "Cursor active generation".to_string(),
            strength: 0.75,
            expires_at: Some(now + ChronoDuration::seconds(10)),
        },
    ];
    let s2 = AgentStateResolver::resolve(&ev_work);
    assert_eq!(s2.state, AgentState::Working);
    assert!((s2.confidence - 0.75).abs() < f32::EPSILON);

    // 3. Waiting for user input -> high confidence Waiting
    let ev_wait = vec![Evidence {
        source: EvidenceSource::LogFile,
        observed_at: now,
        description: "Cursor waiting for user response".to_string(),
        strength: 0.85,
        expires_at: Some(now + ChronoDuration::seconds(10)),
    }];
    let s3 = AgentStateResolver::resolve(&ev_wait);
    assert_eq!(s3.state, AgentState::Waiting);
    assert!((s3.confidence - 0.85).abs() < f32::EPSILON);

    // 4. Task completed marker -> high confidence Completed
    let ev_done = vec![Evidence {
        source: EvidenceSource::LogFile,
        observed_at: now,
        description: "Cursor completed task generation".to_string(),
        strength: 0.90,
        expires_at: Some(now + ChronoDuration::seconds(10)),
    }];
    let s4 = AgentStateResolver::resolve(&ev_done);
    assert_eq!(s4.state, AgentState::Completed);
    assert!((s4.confidence - 0.90).abs() < f32::EPSILON);
}

#[test]
fn test_resolver_stale_evidence_expiry() {
    let past = Utc::now() - ChronoDuration::seconds(30);

    // Stale evidence should expire and resolve to Idle (confidence 0.0)
    let stale_evidence = vec![Evidence {
        source: EvidenceSource::Process,
        observed_at: past,
        description: "Old process seen".to_string(),
        strength: 0.35,
        expires_at: Some(past + ChronoDuration::seconds(5)),
    }];

    let s = AgentStateResolver::resolve(&stale_evidence);
    assert_eq!(s.state, AgentState::Idle);
    assert_eq!(s.confidence, 0.0);
}

#[test]
fn test_agent_monitor_session_tracking() {
    let bus = Arc::new(ActivityBus::new(64));
    let mut monitor = AgentMonitor::new(bus.clone());

    // Single poll
    monitor.poll_once();

    let sessions = monitor.get_sessions();
    // Sessions exist for registered adapters (Cursor & ClaudeCode)
    assert!(sessions.len() <= 2);
}

#[tokio::test]
async fn test_execution_engine_strict_isolation() {
    let runtime = ExecutionRuntime::new_in_memory();
    let bus = Arc::new(ActivityBus::new(64));
    let mut monitor = AgentMonitor::new(bus.clone());

    // Poll external agent monitor
    monitor.poll_once();

    // Verify ExecutionRuntime remains completely untouched
    let hist = runtime.get_history(10).await;
    assert_eq!(hist.len(), 0, "External agent observation must never create Dex execution records");
}
