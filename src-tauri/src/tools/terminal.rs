//! Terminal & Shell Execution Tool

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
        // Clamp LLM-supplied timeout: unbounded (or huge) values turn the
        // approval gate into a multi-minute stall and invite abuse.
        let timeout_ms = args
            .get("timeout_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(30_000)
            .clamp(100, 120_000);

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
        // kill_on_drop: a bare timeout() around output() drops the future
        // but leaves the child running (orphaned shell/side effects).
        cmd.kill_on_drop(true);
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
                    format!("{}... [truncated from {} bytes]", crate::utils::truncate_str(&stdout, max_chars), stdout.len())
                } else {
                    stdout.clone()
                };

                let stderr_display = if stderr.len() > max_chars {
                    format!("{}... [truncated from {} bytes]", crate::utils::truncate_str(&stderr, max_chars), stderr.len())
                } else {
                    stderr.clone()
                };

                let summary = if exit_code == 0 {
                    format!("Command succeeded in {}ms (exit 0):\n{}", duration_ms, stdout_display.trim())
                } else {
                    format!(
                        "Command exited with code {} in {}ms:\nSTDOUT: {}\nSTDERR: {}",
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
