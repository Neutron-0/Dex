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
