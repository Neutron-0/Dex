//! Developer Tools Integration Tests (Terminal, Code Edit, Git)

use dex_lib::tools::code::{ApplyPatchTool, CodeEditTool};
use dex_lib::tools::git::GitStatusTool;
use dex_lib::tools::terminal::ExecuteTerminalTool;
use dex_lib::tools::Tool;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn create_temp_test_dir(prefix: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dex_{}_{}", prefix, nonce));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn test_terminal_command_execution_success() {
    let tool = ExecuteTerminalTool;
    assert_eq!(tool.id(), "execute_terminal_command");
    assert!(tool.requires_approval(&json!({})));

    let cmd_str = if cfg!(target_os = "windows") {
        "Write-Output 'Dex Terminal Tool Online'"
    } else {
        "echo 'Dex Terminal Tool Online'"
    };

    let args = json!({
        "command": cmd_str,
        "timeout_ms": 5000
    });

    let res = tool.execute(args).await;
    assert!(res.is_ok(), "Terminal execution should succeed: {:?}", res.err());

    let output = res.unwrap();
    assert!(output.summary.contains("Dex Terminal Tool Online"));

    if let Some(data) = output.full_data {
        assert_eq!(data.get("exit_code").and_then(|v| v.as_i64()), Some(0));
    } else {
        panic!("Output data missing");
    }
}

#[tokio::test]
async fn test_terminal_command_with_working_directory() {
    let tool = ExecuteTerminalTool;
    let dir = create_temp_test_dir("term_cwd");
    let test_file = dir.join("marker.txt");
    fs::write(&test_file, "found").unwrap();

    let cmd_str = if cfg!(target_os = "windows") {
        "Get-ChildItem"
    } else {
        "ls"
    };

    let args = json!({
        "command": cmd_str,
        "cwd": dir.to_str().unwrap()
    });

    let res = tool.execute(args).await.unwrap();
    assert!(res.summary.contains("marker.txt"));

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_code_edit_exact_replacement() {
    let tool = CodeEditTool;
    assert_eq!(tool.id(), "code_edit");
    assert!(tool.requires_approval(&json!({})));

    let dir = create_temp_test_dir("code_edit");
    let file_path = dir.join("sample.rs");
    fs::write(&file_path, "fn main() {\n    println!(\"old message\");\n}\n").unwrap();

    let args = json!({
        "path": file_path.to_str().unwrap(),
        "target": "old message",
        "replacement": "new Dex intelligence"
    });

    let res = tool.execute(args).await;
    assert!(res.is_ok());

    let updated_content = fs::read_to_string(&file_path).unwrap();
    assert!(updated_content.contains("new Dex intelligence"));
    assert!(!updated_content.contains("old message"));

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_code_edit_ambiguous_duplicate_guard() {
    let tool = CodeEditTool;
    let dir = create_temp_test_dir("code_dup");
    let file_path = dir.join("duplicate.txt");
    fs::write(&file_path, "apple banana apple").unwrap();

    let args = json!({
        "path": file_path.to_str().unwrap(),
        "target": "apple",
        "replacement": "orange"
    });

    let res = tool.execute(args).await;
    assert!(res.is_err(), "Should reject ambiguous duplicate matches");
    let err_str = format!("{:?}", res.err().unwrap());
    assert!(err_str.contains("matches 2 times"));

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_apply_patch_append_and_prepend() {
    let tool = ApplyPatchTool;
    let dir = create_temp_test_dir("patch");
    let file_path = dir.join("log.txt");

    // 1. Initial write / append
    let args1 = json!({
        "path": file_path.to_str().unwrap(),
        "content": "Line 1\n",
        "mode": "append"
    });
    tool.execute(args1).await.unwrap();

    // 2. Append
    let args2 = json!({
        "path": file_path.to_str().unwrap(),
        "content": "Line 2\n",
        "mode": "append"
    });
    tool.execute(args2).await.unwrap();

    // 3. Prepend
    let args3 = json!({
        "path": file_path.to_str().unwrap(),
        "content": "Header\n",
        "mode": "prepend"
    });
    tool.execute(args3).await.unwrap();

    let final_content = fs::read_to_string(&file_path).unwrap();
    assert_eq!(final_content, "Header\nLine 1\nLine 2\n");

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_git_status_tool() {
    let tool = GitStatusTool;
    assert_eq!(tool.id(), "git_status");

    let res = tool.execute(json!({})).await;
    assert!(res.is_ok(), "Git status inspection should succeed");

    let output = res.unwrap();
    assert!(output.summary.contains("Git Repository Status"));
}
