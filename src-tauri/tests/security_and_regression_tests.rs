use dex_lib::engine::laya::LayaEngine;
use dex_lib::engine::llm::LlmClient;
use dex_lib::privacy::{DataEgressPolicy, PrivacyGate, PrivacyPolicy, SecretRedactor};
use dex_lib::tools::code::CodeEditTool;
use dex_lib::tools::files::ReadFileTool;
use dex_lib::tools::terminal::ExecuteTerminalTool;
use dex_lib::tools::Tool;
use dex_lib::utils::{is_local_url, truncate_str, truncate_with_ellipsis};
use serde_json::json;

#[test]
fn test_egress_rejects_localhost_url_bypasses() {
    let local_policy = PrivacyPolicy {
        local_only_mode: true,
        allow_cloud_egress: false,
        ..PrivacyPolicy::default()
    };

    // Bypass attempts that previously matched `.contains("localhost")` or `.contains("127.0.0.1")`
    assert!(DataEgressPolicy::validate_outbound("hello", "https://localhost.evil.com/v1", &local_policy).is_err());
    assert!(DataEgressPolicy::validate_outbound("hello", "https://evil.com/?redirect=localhost", &local_policy).is_err());
    assert!(DataEgressPolicy::validate_outbound("hello", "https://evil.com/127.0.0.1", &local_policy).is_err());

    // Genuine loopback destinations remain allowed
    assert!(DataEgressPolicy::validate_outbound("hello", "http://localhost:11434/v1", &local_policy).is_ok());
    assert!(DataEgressPolicy::validate_outbound("hello", "http://127.0.0.1:8000/api/decide", &local_policy).is_ok());
    assert!(is_local_url("http://[::1]:8000/api/decide"));
}

#[test]
fn test_secret_redactor_unicode_and_extended_patterns() {
    // Regression: Unicode characters whose lowercase expands byte length (e.g. 'İ') + Bearer must not panic
    let unicode_bearer = "İİİ Bearer sk-1234567890abcdef1234567890abcdef123456 trailing";
    assert!(SecretRedactor::contains_secrets(unicode_bearer));
    let redacted = SecretRedactor::redact(unicode_bearer);
    assert!(!redacted.contains("1234567890abcdef"));
    assert!(redacted.contains("[REDACTED_SECRET]"));

    // Extended provider patterns (synthetic dummy values)
    let groq_dummy = format!("gsk_{}", "a".repeat(24));
    assert!(SecretRedactor::contains_secrets(&groq_dummy));
    assert_eq!(SecretRedactor::redact(&groq_dummy), "[REDACTED_SECRET]");

    let google_dummy = format!("AIza{}", "B".repeat(24));
    assert!(SecretRedactor::contains_secrets(&google_dummy));

    let aws_dummy = format!("AKIA{}", "1234567890ABCDEF");
    assert!(SecretRedactor::contains_secrets(&aws_dummy));
}

#[test]
fn test_llm_can_dispatch_respects_local_only_without_mutating_policy() {
    let gate = PrivacyGate::with_policy(PrivacyPolicy {
        local_only_mode: true,
        allow_cloud_egress: false,
        ..PrivacyPolicy::default()
    });

    let cloud_llm = LlmClient::new(
        "groq".to_string(),
        "llama-3.3-70b-versatile".to_string(),
        "sk-abcdefghijklmnopqrstuvwxyz".to_string(),
        "https://api.groq.com/openai/v1".to_string(),
    );

    assert!(!cloud_llm.can_dispatch(&gate));
    // Must NOT silently mutate the user's local_only_mode setting!
    assert!(gate.get_policy().local_only_mode);
    assert!(!gate.get_policy().allow_cloud_egress);

    let local_llm = LlmClient::new(
        "ollama".to_string(),
        "llama3:8b".to_string(),
        String::new(),
        "http://127.0.0.1:11434/v1".to_string(),
    );
    assert!(local_llm.can_dispatch(&gate));
}

#[tokio::test]
async fn test_laya_ping_fails_on_unreachable_endpoint() {
    let engine = LayaEngine::new("http://127.0.0.1:59999/api/decide", true, 0.80);
    let res = engine.ping().await;
    assert!(res.is_err(), "LayaEngine::ping() must fail when endpoint is unreachable");
}

#[test]
fn test_utf8_truncation_all_boundaries() {
    let sample = "Rust 🦀 + Windows 🪟 + 日本語テスト = ✅";
    for i in 0..=sample.len() + 5 {
        let prefix = truncate_str(sample, i);
        assert!(sample.starts_with(prefix));
        let _ = truncate_with_ellipsis(sample, i);
    }
}

#[tokio::test]
async fn test_read_file_and_terminal_utf8_safety_and_negative_cases() {
    // Write a temporary UTF-8 file > 300 bytes with multi-byte emojis crossing byte 300
    let mut temp_path = std::env::temp_dir();
    temp_path.push("dex_utf8_regression_test.txt");
    let content = "🦀".repeat(120); // 480 bytes; byte 300 is inside a 4-byte emoji
    std::fs::write(&temp_path, &content).unwrap();

    let read_tool = ReadFileTool;
    let out = read_tool
        .execute(json!({ "path": temp_path.to_string_lossy().to_string() }))
        .await
        .expect("ReadFileTool should handle multi-byte UTF-8 truncation without panicking");
    assert!(out.summary.contains("480 chars"));
    let _ = std::fs::remove_file(&temp_path);

    // Negative test: missing file
    let missing = read_tool.execute(json!({ "path": "Z:\\nonexistent_dex_file_12345.txt" })).await;
    assert!(missing.is_err());

    // Negative test: CodeEditTool missing target / missing file
    let code_tool = CodeEditTool;
    let missing_args = code_tool.execute(json!({ "path": "Cargo.toml" })).await;
    assert!(missing_args.is_err());

    // Negative test: ExecuteTerminalTool missing command
    let term_tool = ExecuteTerminalTool;
    let missing_cmd = term_tool.execute(json!({})).await;
    assert!(missing_cmd.is_err());
}

#[test]
fn test_privileged_tools_require_approval_in_registry_definitions() {
    let reg = dex_lib::tools::create_default_tool_registry();
    let defs = reg.list_definitions();

    let must_require_approval = [
        "execute_terminal_command",
        "write_file",
        "code_edit",
        "apply_patch",
        "terminal_create_session",
        "terminal_send_input",
        "execute_skill",
        "self_engineer_skill",
    ];

    for tool_id in must_require_approval {
        let def = defs
            .iter()
            .find(|d| d.id == tool_id)
            .unwrap_or_else(|| panic!("Missing tool definition for {tool_id}"));
        assert!(
            def.requires_approval,
            "Privileged tool '{tool_id}' MUST report requires_approval = true"
        );
    }
}

#[test]
fn test_adversarial_url_loopback_edge_cases() {
    // Rejects spoofing, metadata endpoints, 0.0.0.0, and non-local hosts
    assert!(!is_local_url("http://user@localhost.evil.com/api"));
    assert!(!is_local_url("http://169.254.169.254/latest/meta-data/"));
    assert!(!is_local_url("http://0.0.0.0:8000/api"));
    assert!(!is_local_url("https://127.0.0.1.nip.io/api"));

    // Accepts genuine loopback variants
    assert!(is_local_url("http://localhost.:11434/v1"));
    assert!(is_local_url("http://[::ffff:127.0.0.1]:8000/api"));
}

#[test]
fn test_database_concurrent_access_and_shared_vs_reopen_latency() {
    use dex_lib::storage::Database;
    use std::sync::Arc;
    use std::time::Instant;

    let mut db_path = std::env::temp_dir();
    db_path.push(format!("dex_concurrency_bench_{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db_path);

    let shared_db = Arc::new(Database::new(&db_path).expect("create temp db"));
    shared_db.set_kv("bench_key", "bench_val").expect("seed kv");

    // 1. Concurrent 8-thread read/write stress test (400 total ops)
    let start_concurrent = Instant::now();
    let mut handles = Vec::new();
    for tid in 0..8 {
        let db = Arc::clone(&shared_db);
        handles.push(std::thread::spawn(move || {
            for i in 0..25 {
                let k = format!("t{tid}_k{i}");
                let v = format!("v_{i}");
                db.set_kv(&k, &v).expect("concurrent set_kv");
                assert_eq!(db.get_kv(&k).as_deref(), Some(v.as_str()));
            }
        }));
    }
    for h in handles {
        h.join().expect("thread join");
    }
    let concurrent_ms = start_concurrent.elapsed().as_secs_f64() * 1000.0;

    // 2. Compare 50 reads on shared handle vs 50 fresh Database::new() opens
    let start_shared = Instant::now();
    for _ in 0..50 {
        assert_eq!(shared_db.get_kv("bench_key").as_deref(), Some("bench_val"));
    }
    let shared_50_ms = start_shared.elapsed().as_secs_f64() * 1000.0;

    let start_reopen = Instant::now();
    for _ in 0..50 {
        let d = Database::new(&db_path).expect("reopen");
        assert_eq!(d.get_kv("bench_key").as_deref(), Some("bench_val"));
    }
    let reopen_50_ms = start_reopen.elapsed().as_secs_f64() * 1000.0;

    println!(
        "[PERF] 8-thread 400-op SQLite stress: {:.2}ms | 50 shared reads: {:.2}ms | 50 reopen reads: {:.2}ms",
        concurrent_ms, shared_50_ms, reopen_50_ms
    );

    drop(shared_db);
    let _ = std::fs::remove_file(&db_path);
    let _ = std::fs::remove_file(db_path.with_extension("db-wal"));
    let _ = std::fs::remove_file(db_path.with_extension("db-shm"));
}
