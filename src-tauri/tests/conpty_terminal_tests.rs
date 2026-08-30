//! Automated Test Suite for Phase 5: ConPTY Interactive Terminal Multiplexer

use dex_lib::terminal::conpty::{strip_ansi, ConPtyManager};
use dex_lib::tools::terminal_session::{
    TerminalSessionCloseTool, TerminalSessionCreateTool, TerminalSessionReadTool, TerminalSessionSendTool,
};
use dex_lib::tools::Tool;
use serde_json::json;

#[test]
fn test_ansi_escape_code_stripper() {
    let raw = "\x1B[31mError:\x1B[0m Process failed with status \x1B[1m1\x1B[0m";
    let clean = strip_ansi(raw);
    assert_eq!(clean, "Error: Process failed with status 1");
}

#[tokio::test]
async fn test_terminal_session_lifecycle_and_tools() {
    let create_tool = TerminalSessionCreateTool;
    let send_tool = TerminalSessionSendTool;
    let read_tool = TerminalSessionReadTool;
    let close_tool = TerminalSessionCloseTool;

    // 1. Create session
    let create_res = create_tool.execute(json!({
        "shell_type": "powershell",
        "cwd": "."
    })).await.unwrap();

    let create_full = create_res.full_data.as_ref().unwrap();
    let session_id = create_full.get("session_id").and_then(|v| v.as_str()).unwrap().to_string();
    assert!(session_id.starts_with("term_"));

    // 2. Send input
    let send_res = send_tool.execute(json!({
        "session_id": session_id.clone(),
        "input": "echo 'Hello Dex ConPTY'"
    })).await.unwrap();
    let send_full = send_res.full_data.as_ref().unwrap();
    assert_eq!(send_full.get("status").and_then(|v| v.as_str()), Some("input_sent"));

    // 3. Read output
    let read_res = read_tool.execute(json!({
        "session_id": session_id.clone(),
        "max_lines": 10
    })).await.unwrap();
    let read_full = read_res.full_data.as_ref().unwrap();
    let line_count = read_full.get("line_count").and_then(|v| v.as_u64()).unwrap();
    assert!(line_count >= 1);

    // 4. Close session
    let close_res = close_tool.execute(json!({
        "session_id": session_id.clone()
    })).await.unwrap();
    let close_full = close_res.full_data.as_ref().unwrap();
    assert_eq!(close_full.get("status").and_then(|v| v.as_str()), Some("terminated"));

    // 5. Subsequent access should fail gracefully
    let mgr = ConPtyManager::global();
    assert!(mgr.get_session(&session_id).is_none());
}
