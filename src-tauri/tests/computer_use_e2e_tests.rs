use dex_lib::collaboration::{AntiGravityHandoffAdapter, DevelopmentAgentAdapter};
use dex_lib::computer_use::{
    ActionPrimitive, ActionRequest, AutonomyDecision, AutonomyPolicy, AutonomyTier,
    ComputerUseEngine, DesktopObservation, MonitorMetrics, PerceptionBackend,
    UnifiedPerceptionEngine, VerificationSpec, WindowRect,
};
use dex_lib::engine::ExecutionRuntime;
use dex_lib::native::web;
use dex_lib::tools::code::CodeEditTool;
use dex_lib::tools::files::WriteFileTool;
use dex_lib::tools::Tool;
use dex_lib::voice::conversational::{ConversationalSessionManager, ConversationalState};
use dex_lib::voice::router::{ContinuityDirective, DeterministicAction, RoutingDecision, VoiceRouter};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Instant;

#[tokio::test]
async fn scenario_1_native_document_creation_and_verification() {
    let temp_dir = std::env::temp_dir().join(format!("dex_s1_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let doc_path = temp_dir.join("notes.txt");
    let doc_str = doc_path.to_string_lossy().to_string();

    // 1. Verify Tier 2 autonomy policy permits authorized workspace write with checkpoint
    let policy = AutonomyPolicy::with_workspaces(vec![temp_dir.to_string_lossy().to_string()]);
    let write_args = json!({ "path": doc_str, "content": "Dex 2.0 Autonomous Verification" });
    let (tier, decision) = policy.evaluate_tool("write_file", &write_args);
    assert_eq!(tier, AutonomyTier::Tier2WorkspaceOperation);
    assert_eq!(decision, AutonomyDecision::AllowWithCheckpoint);

    // 2. Execute write tool
    let writer = WriteFileTool;
    let out = writer.execute(write_args).await.expect("write_file should succeed");
    assert!(out.summary.contains("Successfully wrote"));

    // 3. Verify via ComputerUseEngine closed-loop FileExists postcondition
    let engine = ComputerUseEngine::new();
    let outcome = engine
        .execute_action(
            ActionRequest {
                task_id: "s1_task".to_string(),
                step_id: "s1_verify".to_string(),
                primitive: ActionPrimitive::ReadUiState,
                verify: VerificationSpec::FileExists {
                    path: doc_path.to_string_lossy().to_string(),
                    expected_substring: Some("Dex 2.0 Autonomous Verification".to_string()),
                },
                max_retries: 1,
                observation_ttl_ms: 5000,
            },
            None,
        )
        .await;

    assert!(outcome.success && outcome.verified);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn scenario_2_browser_intelligence_controlled_test_site() {
    // Ephemeral local HTTP server on 127.0.0.1:0
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let addr = listener.local_addr().unwrap();

    let server_handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let html = "<html><head><title>Dex Test Portal</title></head><body>\
                        <main><h1>Project Dex Status</h1><p>Release Code: DEX-2026-ALPHA</p></main>\
                        </body></html>";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });

    let url = format!("http://127.0.0.1:{}/status", addr.port());
    let start = Instant::now();
    let extracted = web::fetch_url(&url).await.expect("fetch_url should succeed on local test site");
    let fetch_ms = start.elapsed().as_secs_f64() * 1000.0;

    assert!(extracted.contains("DEX-2026-ALPHA"));
    println!("[PERF] Scenario 2 local HTTP observation & extraction: {:.2}ms", fetch_ms);
    let _ = server_handle.join();
}

#[tokio::test]
async fn scenario_3_stale_observation_detection_and_bounded_recovery() {
    let obs_1 = DesktopObservation {
        observation_id: "obs_old".to_string(),
        timestamp_ms: 1000,
        active_hwnd: 101,
        active_title: "Untitled - Notepad".to_string(),
        active_process: "notepad.exe".to_string(),
        is_browser: false,
        window_rect: WindowRect {
            left: 100,
            top: 100,
            width: 800,
            height: 600,
        },
        monitor: MonitorMetrics {
            screen_width: 1920,
            screen_height: 1080,
            dpi_scale: 1.0,
        },
        mouse_x: 200,
        mouse_y: 200,
        frame_hash: Some(11111),
        selected_backend: PerceptionBackend::UiAutomation,
        elements: vec![],
        capture_latency_ms: 4,
    };

    // Simulate window moved & title changed
    let obs_2 = DesktopObservation {
        observation_id: "obs_new".to_string(),
        timestamp_ms: 1500,
        active_title: "Save As".to_string(),
        window_rect: WindowRect {
            left: 150,
            top: 120,
            width: 800,
            height: 600,
        },
        ..obs_1.clone()
    };

    assert!(obs_1.is_stale_compared_to(&obs_2, 5000));

    // Bounded recovery when expected postcondition is missing (must not loop infinitely)
    let engine = ComputerUseEngine::new();
    let outcome = engine
        .execute_action(
            ActionRequest {
                task_id: "s3_recovery".to_string(),
                step_id: "s3_step".to_string(),
                primitive: ActionPrimitive::ReadUiState,
                verify: VerificationSpec::WindowAppeared {
                    title_contains: "__NONEXISTENT_DEX_DIALOG_99999__".to_string(),
                },
                max_retries: 2,
                observation_ttl_ms: 5000,
            },
            Some(&obs_1),
        )
        .await;

    assert!(!outcome.success);
    assert!(!outcome.verified);
    assert_eq!(outcome.recovery_attempts, 2);
}

#[tokio::test]
async fn scenario_4_autonomous_engineering_task_and_handoff_verification() {
    let repo_dir = std::env::temp_dir().join(format!("dex_s4_repo_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo_dir);
    std::fs::create_dir_all(&repo_dir).unwrap();

    // Initialize a controlled test Git repo with a buggy JS module and a test script
    let _ = std::process::Command::new("git")
        .args(["init"])
        .current_dir(&repo_dir)
        .output();

    let math_file = repo_dir.join("math.mjs");
    std::fs::write(&math_file, "export function add(a, b) { return a - b; }\n").unwrap();

    let test_file = repo_dir.join("math.test.mjs");
    std::fs::write(
        &test_file,
        "import assert from 'node:assert/strict'; import { add } from './math.mjs'; assert.equal(add(2, 3), 5);\n",
    )
    .unwrap();

    let adapter = AntiGravityHandoffAdapter::new();
    let handoff = AntiGravityHandoffAdapter::build_handoff(
        &repo_dir,
        "test-math-repo",
        "Fix add(a, b) bug in math.mjs",
        vec!["math.mjs".to_string(), "math.test.mjs".to_string()],
        vec!["node math.test.mjs exits 0".to_string()],
    );

    let dispatched = adapter.dispatch_handoff(&handoff).await.expect("dispatch handoff");
    assert!(dispatched.artifact_path.exists());

    // 1. Verify test fails before fix
    let pre_check = adapter
        .verify_handoff_outcome(&repo_dir, Some("node math.test.mjs"))
        .await
        .expect("pre-fix verify");
    assert!(!pre_check.verified);
    assert_ne!(pre_check.test_exit_code, Some(0));

    // 2. Apply fix via CodeEditTool
    let editor = CodeEditTool;
    editor
        .execute(json!({
            "path": math_file.to_string_lossy().to_string(),
            "target": "return a - b;",
            "replacement": "return a + b;"
        }))
        .await
        .expect("code_edit should fix add()");

    // 3. Re-verify independently
    let post_check = adapter
        .verify_handoff_outcome(&repo_dir, Some("node math.test.mjs"))
        .await
        .expect("post-fix verify");
    assert!(post_check.verified);
    assert_eq!(post_check.test_exit_code, Some(0));

    let _ = std::fs::remove_dir_all(&repo_dir);
}

#[tokio::test]
async fn scenario_5_voice_interruption_and_continuity() {
    // 1. Conversational barge-in preserves active task context
    let mgr = ConversationalSessionManager::new(10);
    mgr.bind_task_context(
        Some("exec_123".to_string()),
        Some("Open VS Code and run tests".to_string()),
    );
    mgr.set_state(ConversationalState::SpeakingResponse);

    let (was_speaking, task_id, prev_goal) =
        mgr.interrupt_and_preserve_context(Some("Actually, change that to run clippy"));
    assert!(was_speaking);
    assert_eq!(task_id.as_deref(), Some("exec_123"));
    assert_eq!(prev_goal.as_deref(), Some("Open VS Code and run tests"));
    assert_eq!(mgr.get_state(), ConversationalState::ActiveListening);

    // 2. VoiceRouter continuity directives
    let cases = [
        ("Wait, don't do that", ContinuityDirective::StopOrPause),
        ("Use the other window", ContinuityDirective::SwitchWindow),
        ("Actually, change that to dark mode", ContinuityDirective::ModifyLastAction),
        ("Explain what you're doing", ContinuityDirective::ExplainCurrentAction),
        ("Continue", ContinuityDirective::ResumeOrContinue),
        ("Undo that if possible", ContinuityDirective::UndoLastAction),
    ];

    for (utterance, expected_dir) in cases {
        match VoiceRouter::route(utterance) {
            RoutingDecision::Deterministic {
                action: DeterministicAction::TaskContinuity { directive, .. },
                ..
            } => assert_eq!(directive, expected_dir, "Failed for '{utterance}'"),
            other => panic!("Expected TaskContinuity for '{utterance}', got {other:?}"),
        }
    }

    // 3. Cancel active ExecutionRuntime task cleanly
    let runtime = ExecutionRuntime::new_offline_in_memory();
    let exec_id = runtime
        .start_execution("What is my current system memory usage?".to_string())
        .await
        .unwrap();
    runtime.cancel_execution(&exec_id).await.unwrap();
    let exec = runtime.get_execution(&exec_id).await.unwrap();
    assert_eq!(exec.status, dex_lib::engine::ExecutionStatus::Cancelled);
}

#[tokio::test]
async fn test_autonomy_tiers_and_perception_latency_benchmark() {
    let policy = AutonomyPolicy::with_workspaces(vec!["d:\\Vault\\Dex".to_string()]);

    // Tier 4 destructive command must be blocked
    let (tier4, dec4) = policy.evaluate_tool(
        "execute_terminal_command",
        &json!({ "command": "Format-Volume -DriveLetter C" }),
    );
    assert_eq!(tier4, AutonomyTier::Tier4RestrictedBlocked);
    assert!(matches!(dec4, AutonomyDecision::Block { .. }));

    // Tier 2 outside workspace requires approval
    let (tier2, dec2) = policy.evaluate_tool(
        "write_file",
        &json!({ "path": "C:\\Windows\\System32\\drivers\\etc\\hosts", "content": "x" }),
    );
    assert_eq!(tier2, AutonomyTier::Tier2WorkspaceOperation);
    assert!(matches!(dec2, AutonomyDecision::RequireApproval { .. }));

    // Measure live Windows observation latency (without screenshot vs with frame hash)
    let perception = UnifiedPerceptionEngine::new();
    let t0 = Instant::now();
    let obs_semantic = perception.observe(false).await;
    let semantic_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let obs_visual = perception.observe(true).await;
    let visual_ms = t1.elapsed().as_secs_f64() * 1000.0;

    println!(
        "[PERF] Perception observe(semantic-only): {:.2}ms ({} elements via {:?}) | observe(with frame_hash): {:.2}ms",
        semantic_ms,
        obs_semantic.elements.len(),
        obs_semantic.selected_backend,
        visual_ms
    );
    assert!(!obs_semantic.observation_id.is_empty());
    assert!(obs_visual.timestamp_ms >= obs_semantic.timestamp_ms);
}

#[test]
fn computer_use_alias_cannot_weaken_tiers() {
    // Regression: computer_use primitives used to default to Tier1, so a
    // Win+R -> powershell -> type chain ran approval-free while the same
    // actions via standalone tools were Tier3.
    let policy = AutonomyPolicy::default();

    let (tier, dec) = policy.evaluate_tool(
        "computer_use",
        &json!({ "primitive": "send_hotkey", "combination": "win+r" }),
    );
    assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);
    assert!(matches!(dec, AutonomyDecision::RequireApproval { .. }));

    let (tier, _) = policy.evaluate_tool(
        "computer_use",
        &json!({ "primitive": "type_text", "text": "powershell -enc AAAA" }),
    );
    assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);

    let (tier, _) = policy.evaluate_tool(
        "computer_use",
        &json!({ "primitive": "paste_text" }),
    );
    assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);

    // Bare shell names are code execution, not friendly aliases.
    let (tier, _) = policy.evaluate_tool(
        "computer_use",
        &json!({ "primitive": "open_app", "app_name": "powershell" }),
    );
    assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);

    let (tier, _) = policy.evaluate_tool(
        "launch_app",
        &json!({ "app_name": "C:\\Windows\\System32\\cmd.exe" }),
    );
    assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);

    // Destructive click targets escalate; benign ones stay Tier1.
    let (tier, _) = policy.evaluate_tool(
        "computer_use",
        &json!({ "primitive": "click_element", "target": "Delete file permanently" }),
    );
    assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);

    let (tier, dec) = policy.evaluate_tool(
        "computer_use",
        &json!({ "primitive": "click_element", "target": "Settings gear icon" }),
    );
    assert_eq!(tier, AutonomyTier::Tier1ReversibleInteraction);
    assert_eq!(dec, AutonomyDecision::AllowAutonomous);

    // Read-only primitives stay Tier0.
    let (tier, _) = policy.evaluate_tool(
        "computer_use",
        &json!({ "primitive": "read_ui_state" }),
    );
    assert_eq!(tier, AutonomyTier::Tier0Observation);

    // Closing a tab can destroy unsaved form state; listing cannot.
    let (tier, _) = policy.evaluate_tool(
        "browser_tabs",
        &json!({ "action": "close", "tab_id": "42" }),
    );
    assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);
    let (tier, _) = policy.evaluate_tool("browser_tabs", &json!({ "action": "list" }));
    assert_eq!(tier, AutonomyTier::Tier1ReversibleInteraction);
}

#[test]
fn wait_for_window_tool_is_registered_and_read_only() {
    use dex_lib::computer_use::{AutonomyDecision, AutonomyPolicy, AutonomyTier};
    use dex_lib::tools::create_default_tool_registry;

    let registry = create_default_tool_registry();
    let tool = registry
        .get("wait_for_window")
        .expect("wait_for_window must be registered");
    assert!(
        !tool.requires_approval(&serde_json::json!({ "query": "notepad" })),
        "a read-only wait must not require approval"
    );

    let (tier, decision) =
        AutonomyPolicy::default().evaluate_tool("wait_for_window", &serde_json::json!({ "query": "notepad" }));
    assert_eq!(tier, AutonomyTier::Tier0Observation);
    assert!(matches!(decision, AutonomyDecision::AllowAutonomous));

    // Screen-change waits are observation-class too: they read pixels, never
    // move the cursor or type. Privacy still gates the capture at execute().
    let screen_wait = registry
        .get("wait_for_screen_change")
        .expect("wait_for_screen_change must be registered");
    assert!(
        !screen_wait.requires_approval(&serde_json::json!({ "mode": "settle" })),
        "waiting for the screen must not require approval"
    );
    let (tier, decision) = AutonomyPolicy::current()
        .evaluate_tool("wait_for_screen_change", &serde_json::json!({ "mode": "change" }));
    assert_eq!(tier, AutonomyTier::Tier0Observation);
    assert!(matches!(decision, AutonomyDecision::AllowAutonomous));

    // Region screenshots are observation-class too (privacy gate still
    // applies at execute time, like take_screenshot).
    let region_shot = registry
        .get("take_region_screenshot")
        .expect("take_region_screenshot must be registered");
    assert!(!region_shot.requires_approval(&serde_json::json!({
        "x": 0, "y": 0, "width": 10, "height": 10
    })));
    let (tier, decision) = AutonomyPolicy::current().evaluate_tool(
        "take_region_screenshot",
        &serde_json::json!({ "x": 0, "y": 0, "width": 10, "height": 10 }),
    );
    assert_eq!(tier, AutonomyTier::Tier0Observation);
    assert!(matches!(decision, AutonomyDecision::AllowAutonomous));
}

#[tokio::test]
async fn cancelled_token_aborts_inflight_wait_without_actuating() {
    use dex_lib::cancel::{scope, CancellationToken};
    use dex_lib::computer_use::{
        ActionPrimitive, ActionRequest, ComputerUseEngine, VerificationSpec,
    };

    let engine = ComputerUseEngine::new();
    let token = CancellationToken::new();
    token.cancel();

    let req = ActionRequest {
        task_id: "cancel_test".to_string(),
        step_id: "wait".to_string(),
        primitive: ActionPrimitive::WaitForState {
            target_or_title: "window-that-never-appears-xyz".to_string(),
            timeout_ms: 5_000,
        },
        verify: VerificationSpec::None,
        max_retries: 0,
        observation_ttl_ms: 5_000,
    };

    let started = std::time::Instant::now();
    let outcome = scope(token, engine.execute_action(req, None)).await;
    let elapsed = started.elapsed();

    assert!(!outcome.success, "cancelled action must not report success");
    assert!(
        elapsed < std::time::Duration::from_secs(4),
        "cancelled action should abort promptly, not wait out the 5s timeout (took {elapsed:?})"
    );
    let reason = outcome.trace.failure_reason.clone().unwrap_or_default();
    assert!(
        reason.to_lowercase().contains("cancel"),
        "failure reason must name cancellation: {reason}"
    );
}

#[test]
fn foreground_binding_refuses_drifted_or_forged_windows() {
    use dex_lib::native::win32;

    // Empty guard must never mean "allow" (contains("") would match anything).
    assert!(win32::assert_foreground_matches("").is_err());
    assert!(win32::assert_foreground_matches("   ").is_err());
    // A guard that cannot plausibly be foreground must refuse, not pass.
    assert!(win32::assert_foreground_matches("definitely-not-a-window-xyz").is_err());

    // Read-only checks only: no focus changes, nothing is typed.
    if let Some(current) = win32::foreground_window() {
        assert!(win32::verify_foreground(&current).is_ok());

        let mut forged_hwnd = current.clone();
        forged_hwnd.hwnd = -1;
        assert!(
            win32::verify_foreground(&forged_hwnd).is_err(),
            "a different hwnd must be refused"
        );

        if !current.process_name.is_empty() {
            // HWND reuse: same handle, different process → refuse.
            let mut reused = current.clone();
            reused.process_name = "definitely-not-the-same.exe".to_string();
            assert!(
                win32::verify_foreground(&reused).is_err(),
                "same hwnd but different process must be refused"
            );
            // The bound app's own name is accepted as a tool-level guard.
            assert!(win32::assert_foreground_matches(&current.process_name).is_ok());
        }
        assert!(window_title_guard_accepts(&current.title));
    }
}

fn window_title_guard_accepts(title: &str) -> bool {
    use dex_lib::native::win32;
    // Titles are matched case-insensitively; skip blank titles (own window).
    let probe = title.trim();
    probe.is_empty() || win32::assert_foreground_matches(&probe.to_ascii_lowercase()).is_ok()
}

#[test]
fn strict_input_parsers_reject_garbage_without_sending() {
    // All of these must fail *before* any SendInput/mouse_event fires.
    assert!(dex_lib::native::win32::send_hotkey("Win+Bogus+R").is_err());
    assert!(dex_lib::native::win32::send_hotkey("Ctrl+Shift").is_err()); // modifier-only
    assert!(dex_lib::native::win32::send_hotkey("").is_err());
    assert!(dex_lib::native::win32::send_hotkey("Ctrl+Ctrl+A").is_err()); // duplicate
    assert!(dex_lib::native::win32::send_hotkey("Ctrl+Alt+Shift+F24+Extra+More").is_err()); // >4 parts
    assert!(dex_lib::native::win32::scroll_mouse(100_000).is_err());
    assert!(dex_lib::native::win32::type_text("").is_err());
}

#[tokio::test]
async fn dry_run_previews_plan_without_dispatching() {
    use dex_lib::engine::{ExecutionStatus, StepStatus};

    async fn wait_completed(
        runtime: &ExecutionRuntime,
        id: &str,
    ) -> dex_lib::engine::Execution {
        for _ in 0..150 {
            let exec = runtime.get_execution(id).await.expect("execution exists");
            if matches!(
                exec.status,
                ExecutionStatus::Completed
                    | ExecutionStatus::Failed
                    | ExecutionStatus::Cancelled
            ) {
                return exec;
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        panic!("dry-run execution did not terminate");
    }

    let runtime = ExecutionRuntime::new_offline_in_memory();

    // Tier1 friendly launch: previewed, never dispatched.
    let id = runtime
        .start_execution_with_options("launch notepad".to_string(), true)
        .await
        .unwrap();
    let exec = wait_completed(&runtime, &id).await;
    assert!(exec.dry_run);
    assert_eq!(exec.status, ExecutionStatus::Completed);
    assert!(!exec.steps.is_empty());
    for step in &exec.steps {
        assert_eq!(step.status, StepStatus::Success, "step: {:?}", step.intent);
        let obs = step.observation_summary.clone().unwrap_or_default();
        assert!(obs.contains("DRY RUN"), "observation missing dry-run marker: {obs}");
    }
    assert!(
        exec.steps
            .iter()
            .any(|s| s.observation_summary.as_deref().unwrap_or("").contains("launch_app")),
        "preview should name the would-be tool"
    );
    let answer = exec.final_answer.clone().unwrap_or_default();
    assert!(answer.starts_with("[Dry run"), "final answer should be marked: {answer}");

    // Tier3 path launch (approval-tier): dry-run previews instead of parking
    // in WaitingApproval forever or — worse — dispatching.
    let id2 = runtime
        .start_execution_with_options(
            r"launch C:\Windows\System32\cmd.exe".to_string(),
            true,
        )
        .await
        .unwrap();
    let exec2 = wait_completed(&runtime, &id2).await;
    assert_eq!(exec2.status, ExecutionStatus::Completed);
    assert!(
        exec2.steps.iter().all(|s| s.status == StepStatus::Success),
        "approval-tier steps must simulate to Success in dry-run"
    );
}
