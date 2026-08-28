// scripts/add-tools.cjs
const fs = require('fs');
const path = require('path');

const rootDir = path.resolve(__dirname, '..');

function writeFile(relPath, content) {
  const fullPath = path.join(rootDir, relPath);
  fs.mkdirSync(path.dirname(fullPath), { recursive: true });
  fs.writeFileSync(fullPath, content.trim() + '\n', 'utf8');
  console.log(`[add-tools] Wrote ${relPath}`);
}

// 1. src-tauri/src/tools/terminal.rs
const terminalTool = `//! Terminal & Shell Execution Tool

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::process::Command;

pub struct ExecuteTerminalTool;

#[async_trait]
impl Tool for ExecuteTerminalTool {
    fn id(&self) -> &'static str {
        "execute_terminal_command"
    }

    fn name(&self) -> &'static str {
        "Execute Terminal Command"
    }

    fn description(&self) -> &'static str {
        "Execute a shell command (PowerShell, CMD, or Bash) with stdout/stderr capture and timeout controls."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["command"],
            "properties": {
                "command": {
                    "type": "string",
                    "description": "The shell command string to execute"
                },
                "cwd": {
                    "type": "string",
                    "description": "Optional working directory in which to execute the command"
                },
                "timeout_ms": {
                    "type": "integer",
                    "description": "Execution timeout in milliseconds (default: 30000ms)"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let command_str = args
            .get("command")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'command' argument".into()))?;

        let cwd_opt = args.get("cwd").and_then(|v| v.as_str());
        let timeout_ms = args
            .get("timeout_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(30_000);

        let start_time = Instant::now();

        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoProfile", "-NonInteractive", "-Command", command_str]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", command_str]);
            c
        };

        if let Some(cwd) = cwd_opt {
            let p = Path::new(cwd);
            if p.is_dir() {
                cmd.current_dir(p);
            }
        }

        let timeout_dur = Duration::from_millis(timeout_ms);
        let output_res = tokio::time::timeout(timeout_dur, cmd.output()).await;

        let duration_ms = start_time.elapsed().as_millis() as u64;

        match output_res {
            Ok(Ok(output)) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let exit_code = output.status.code().unwrap_or(-1);

                // Truncate large outputs to prevent IPC buffer bloat
                let max_chars = 32_000;
                let stdout_display = if stdout.len() > max_chars {
                    format!("{}... [truncated from {} bytes]", &stdout[..max_chars], stdout.len())
                } else {
                    stdout.clone()
                };

                let stderr_display = if stderr.len() > max_chars {
                    format!("{}... [truncated from {} bytes]", &stderr[..max_chars], stderr.len())
                } else {
                    stderr.clone()
                };

                let summary = if exit_code == 0 {
                    format!("Command succeeded in {}ms (exit 0):\\n{}", duration_ms, stdout_display.trim())
                } else {
                    format!(
                        "Command exited with code {} in {}ms:\\nSTDOUT: {}\\nSTDERR: {}",
                        exit_code, duration_ms, stdout_display.trim(), stderr_display.trim()
                    )
                };

                let data = json!({
                    "command": command_str,
                    "exit_code": exit_code,
                    "duration_ms": duration_ms,
                    "stdout": stdout,
                    "stderr": stderr
                });

                Ok(ToolOutput::with_data(summary, data))
            }
            Ok(Err(e)) => Err(ToolError::ExecutionFailed(format!("Failed to spawn process: {e}"))),
            Err(_) => Err(ToolError::ExecutionFailed(format!("Command timed out after {}ms", timeout_ms))),
        }
    }
}
`;

writeFile('src-tauri/src/tools/terminal.rs', terminalTool);

// 2. src-tauri/src/tools/code.rs
const codeTool = `//! Source Code Editing & Patching Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use std::fs;
use std::path::Path;

pub struct CodeEditTool;

#[async_trait]
impl Tool for CodeEditTool {
    fn id(&self) -> &'static str {
        "code_edit"
    }

    fn name(&self) -> &'static str {
        "Code Edit"
    }

    fn description(&self) -> &'static str {
        "Perform exact string replacements or edits in source code files with single-occurrence verification."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Files
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["path", "target", "replacement"],
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the target file to edit"
                },
                "target": {
                    "type": "string",
                    "description": "Exact text chunk in the file to replace"
                },
                "replacement": {
                    "type": "string",
                    "description": "New replacement content"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let path_str = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'path'".into()))?;
        let target = args
            .get("target")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'target'".into()))?;
        let replacement = args
            .get("replacement")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'replacement'".into()))?;

        let path = Path::new(path_str);
        if !path.exists() {
            return Err(ToolError::ExecutionFailed(format!("File does not exist: {}", path_str)));
        }

        let content = fs::read_to_string(path)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to read file: {e}")))?;

        let matches: Vec<_> = content.match_indices(target).collect();
        if matches.is_empty() {
            return Err(ToolError::ExecutionFailed(format!(
                "Target content not found in file '{}'",
                path_str
            )));
        }
        if matches.len() > 1 {
            return Err(ToolError::ExecutionFailed(format!(
                "Target content matches {} times in '{}'. Please provide more surrounding context to disambiguate.",
                matches.len(),
                path_str
            )));
        }

        let updated = content.replacen(target, replacement, 1);
        fs::write(path, &updated)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to write file: {e}")))?;

        let summary = format!(
            "Successfully edited '{}' (replaced {} chars with {} chars)",
            path_str,
            target.len(),
            replacement.len()
        );

        let data = json!({
            "path": path_str,
            "replaced_bytes": target.len(),
            "new_bytes": replacement.len(),
            "total_file_bytes": updated.len()
        });

        Ok(ToolOutput::with_data(summary, data))
    }
}

pub struct ApplyPatchTool;

#[async_trait]
impl Tool for ApplyPatchTool {
    fn id(&self) -> &'static str {
        "apply_patch"
    }

    fn name(&self) -> &'static str {
        "Apply Code Patch"
    }

    fn description(&self) -> &'static str {
        "Append or prepend content to an existing source file safely."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Files
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["path", "content", "mode"],
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the target file"
                },
                "content": {
                    "type": "string",
                    "description": "Content to append or prepend"
                },
                "mode": {
                    "type": "string",
                    "enum": ["append", "prepend"],
                    "description": "Whether to append to the end or prepend to the beginning"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let path_str = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'path'".into()))?;
        let content = args
            .get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'content'".into()))?;
        let mode = args
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("append");

        let path = Path::new(path_str);
        let existing = if path.exists() {
            fs::read_to_string(path)
                .map_err(|e| ToolError::ExecutionFailed(format!("Failed to read file: {e}")))?
        } else {
            String::new()
        };

        let new_content = if mode == "prepend" {
            format!("{}{}", content, existing)
        } else {
            format!("{}{}", existing, content)
        };

        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        fs::write(path, &new_content)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to write file: {e}")))?;

        let summary = format!(
            "Successfully {}ed {} bytes to '{}'",
            mode,
            content.len(),
            path_str
        );

        Ok(ToolOutput::with_data(
            summary,
            json!({ "path": path_str, "mode": mode, "bytes_written": content.len() }),
        ))
    }
}
`;

writeFile('src-tauri/src/tools/code.rs', codeTool);

// 3. src-tauri/src/tools/git.rs
const gitTool = `//! Git Repository Status & Inspection Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use std::path::Path;
use tokio::process::Command;

pub struct GitStatusTool;

#[async_trait]
impl Tool for GitStatusTool {
    fn id(&self) -> &'static str {
        "git_status"
    }

    fn name(&self) -> &'static str {
        "Git Status & Repository Info"
    }

    fn description(&self) -> &'static str {
        "Inspect active Git branch, staged/unstaged changes, untracked files, and recent commit history."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Files
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "repo_path": {
                    "type": "string",
                    "description": "Optional repository path (defaults to current workspace)"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let repo_path = args.get("repo_path").and_then(|v| v.as_str());

        let mut status_cmd = Command::new("git");
        status_cmd.args(["status", "--porcelain", "-b"]);

        let mut log_cmd = Command::new("git");
        log_cmd.args(["log", "-n", "5", "--oneline"]);

        if let Some(p) = repo_path {
            let path = Path::new(p);
            if path.is_dir() {
                status_cmd.current_dir(path);
                log_cmd.current_dir(path);
            }
        }

        let status_out = status_cmd
            .output()
            .await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to run git status: {e}")))?;

        let log_out = log_cmd
            .output()
            .await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to run git log: {e}")))?;

        let status_str = String::from_utf8_lossy(&status_out.stdout).to_string();
        let log_str = String::from_utf8_lossy(&log_out.stdout).to_string();

        let mut lines = status_str.lines();
        let branch_header = lines.next().unwrap_or("## unknown");
        let changed_files: Vec<String> = lines.map(|l| l.to_string()).collect();

        let summary = format!(
            "Git Repository Status:\\nBranch: {}\\nChanged Files ({}):\\n{}\\n\\nRecent Commits:\\n{}",
            branch_header.trim_start_matches("## "),
            changed_files.len(),
            if changed_files.is_empty() { "Clean working tree".into() } else { changed_files.join("\\n") },
            log_str.trim()
        );

        let data = json!({
            "branch": branch_header.trim_start_matches("## "),
            "changed_files": changed_files,
            "recent_commits": log_str.lines().collect::<Vec<_>>()
        });

        Ok(ToolOutput::with_data(summary, data))
    }
}
`;

writeFile('src-tauri/src/tools/git.rs', gitTool);

// 4. src-tauri/tests/developer_tools_tests.rs
const devTests = `//! Developer Tools Integration Tests (Terminal, Code Edit, Git)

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
    fs::write(&file_path, "fn main() {\\n    println!(\\"old message\\");\\n}\\n").unwrap();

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
        "content": "Line 1\\n",
        "mode": "append"
    });
    tool.execute(args1).await.unwrap();

    // 2. Append
    let args2 = json!({
        "path": file_path.to_str().unwrap(),
        "content": "Line 2\\n",
        "mode": "append"
    });
    tool.execute(args2).await.unwrap();

    // 3. Prepend
    let args3 = json!({
        "path": file_path.to_str().unwrap(),
        "content": "Header\\n",
        "mode": "prepend"
    });
    tool.execute(args3).await.unwrap();

    let final_content = fs::read_to_string(&file_path).unwrap();
    assert_eq!(final_content, "Header\\nLine 1\\nLine 2\\n");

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
`;

writeFile('src-tauri/tests/developer_tools_tests.rs', devTests);

console.log('[add-tools] Tools and test suite generation complete.');

