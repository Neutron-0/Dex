//! SQLite Database Persistence Unit & Integration Tests

use dex_lib::engine::{ExecutionStatus, ExecutionSummary};
use dex_lib::storage::Database;

#[test]
fn test_kv_store_operations() {
    let db = Database::open_in_memory().expect("Failed to open in-memory db");

    assert_eq!(db.get_kv("non_existent"), None);

    db.set_kv("active_model_id", "vosk-small-en-us").expect("Set failed");
    assert_eq!(db.get_kv("active_model_id"), Some("vosk-small-en-us".to_string()));

    // Overwrite
    db.set_kv("active_model_id", "whisper-base-en-ggml").expect("Update failed");
    assert_eq!(db.get_kv("active_model_id"), Some("whisper-base-en-ggml".to_string()));

    // Delete
    db.delete_kv("active_model_id").expect("Delete failed");
    assert_eq!(db.get_kv("active_model_id"), None);
}

#[test]
fn test_execution_history_persistence() {
    let db = Database::open_in_memory().expect("Failed to open in-memory db");

    let summary1 = ExecutionSummary {
        id: "exec_test_1".to_string(),
        goal: "Query system statistics and hardware load".to_string(),
        status: ExecutionStatus::Completed,
        created_at_ms: 1700000000000,
        duration_ms: Some(250),
        step_count: 2,
        has_error: false,
        dry_run: false,
    };

    let summary2 = ExecutionSummary {
        id: "exec_test_2".to_string(),
        goal: "Capture screen and summarize window state".to_string(),
        status: ExecutionStatus::Failed,
        created_at_ms: 1700000005000,
        duration_ms: Some(120),
        step_count: 1,
        has_error: true,
        dry_run: true,
    };

    db.save_execution(&summary1, Some("CPU: 15%"), None)
        .expect("Save exec 1 failed");
    db.save_execution(&summary2, None, None).expect("Save exec 2 failed");

    let history = db.get_execution_history(10).expect("Get history failed");
    assert_eq!(history.len(), 2);
    // Ordered DESC by created_at_ms
    assert_eq!(history[0].id, "exec_test_2");
    assert_eq!(history[0].status, ExecutionStatus::Failed);
    // dry_run persisted (was hardcoded false for DB rows before).
    assert!(history[0].dry_run, "dry_run flag must round-trip");
    assert_eq!(history[1].id, "exec_test_1");
    assert_eq!(history[1].status, ExecutionStatus::Completed);
    assert!(!history[1].dry_run);
}

#[test]
fn test_semantic_memory_persistence() {
    let db = Database::open_in_memory().expect("Failed to open in-memory db");

    assert_eq!(db.get_memory("user_name"), None);

    db.set_memory("user_name", "Test User").expect("Set memory failed");
    assert_eq!(db.get_memory("user_name"), Some("Test User".to_string()));

    db.set_memory("project", "Dex").expect("Set memory failed");
    let mems = db.list_memories();
    assert_eq!(mems.len(), 2);

    let deleted = db.delete_memory("user_name").expect("Delete memory failed");
    assert!(deleted);
    assert_eq!(db.get_memory("user_name"), None);
    assert_eq!(db.list_memories().len(), 1);
}
