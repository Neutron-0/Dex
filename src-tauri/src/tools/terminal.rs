//! Terminal & Shell Execution Tool

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncRead;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

/// Per-stream capture cap. Output beyond this is drained (so the child
/// never blocks on a full pipe) but discarded, with the true byte total
/// still counted for the truncation notice.
const MAX_STREAM_BYTES: usize = 1_000_000;

/// Drain a child pipe into a shared buffer, retaining at most `cap` bytes
/// while counting every byte seen.
async fn read_capped<R: AsyncRead + Unpin>(
    mut reader: R,
    buf: Arc<std::sync::Mutex<Vec<u8>>>,
    total: Arc<AtomicUsize>,
    cap: usize,
) {
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                total.fetch_add(n, Ordering::Relaxed);
                let mut guard = buf.lock().unwrap_or_else(|e| e.into_inner());
                if guard.len() < cap {
                    let take = (cap - guard.len()).min(n);
                    guard.extend_from_slice(&chunk[..take]);
                }
            }
        }
    }
}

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

        cmd.stdin(std::process::Stdio::null());
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::piped());
        // kill_on_drop: dropping the child (timeout/cancel return paths)
        // kills the shell instead of orphaning it with side effects.
        cmd.kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to spawn process: {e}")))?;

        let stdout_buf = Arc::new(std::sync::Mutex::new(Vec::new()));
        let stderr_buf = Arc::new(std::sync::Mutex::new(Vec::new()));
        let stdout_total = Arc::new(AtomicUsize::new(0));
        let stderr_total = Arc::new(AtomicUsize::new(0));

        let out_task = child.stdout.take().map(|pipe| {
            tokio::spawn(read_capped(
                pipe,
                stdout_buf.clone(),
                stdout_total.clone(),
                MAX_STREAM_BYTES,
            ))
        });
        let err_task = child.stderr.take().map(|pipe| {
            tokio::spawn(read_capped(
                pipe,
                stderr_buf.clone(),
                stderr_total.clone(),
                MAX_STREAM_BYTES,
            ))
        });

        // Poll for exit so cooperative cancellation and the deadline are
        // observed promptly; dropping `child` on either error path kills
        // the process via kill_on_drop.
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if let Err(reason) = crate::cancel::check() {
                        if let Some(t) = &out_task {
                            t.abort();
                        }
                        if let Some(t) = &err_task {
                            t.abort();
                        }
                        return Err(ToolError::ExecutionFailed(format!(
                            "Terminal command {reason}"
                        )));
                    }
                    if Instant::now() >= deadline {
                        if let Some(t) = &out_task {
                            t.abort();
                        }
                        if let Some(t) = &err_task {
                            t.abort();
                        }
                        return Err(ToolError::ExecutionFailed(format!(
                            "Command timed out after {}ms",
                            timeout_ms
                        )));
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(e) => {
                    return Err(ToolError::ExecutionFailed(format!(
                        "Failed to wait for process: {e}"
                    )));
                }
            }
        };

        // Readers hit EOF once the child exits (brief grace for pipes
        // inherited by grandchildren, then abort and keep what we have).
        for task in [out_task, err_task].into_iter().flatten() {
            let _ = tokio::time::timeout(Duration::from_secs(1), task).await;
        }

        let duration_ms = start_time.elapsed().as_millis() as u64;
        let stdout_bytes = stdout_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let stderr_bytes = stderr_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let stdout_total = stdout_total.load(Ordering::Relaxed);
        let stderr_total = stderr_total.load(Ordering::Relaxed);
        let stdout = String::from_utf8_lossy(&stdout_bytes).to_string();
        let stderr = String::from_utf8_lossy(&stderr_bytes).to_string();
        let exit_code = status.code().unwrap_or(-1);

        // Truncate for display; the data payload carries the same capped
        // text (never the unbounded raw stream).
        let max_chars = 32_000;
        let display = |text: &str, total: usize| {
            if total > max_chars {
                format!(
                    "{}... [truncated from {} bytes]",
                    crate::utils::truncate_str(text, max_chars),
                    total
                )
            } else {
                text.to_string()
            }
        };
        let stdout_display = display(&stdout, stdout_total);
        let stderr_display = display(&stderr, stderr_total);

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
            "stderr": stderr,
            "stdout_truncated": stdout_total > MAX_STREAM_BYTES,
            "stderr_truncated": stderr_total > MAX_STREAM_BYTES,
        });

        Ok(ToolOutput::with_data(summary, data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runs_command_and_reports_exit_code() {
        let tool = ExecuteTerminalTool;
        let out = tool
            .execute(json!({ "command": "Write-Output hello-dex" }))
            .await
            .expect("echo command must succeed");
        assert!(out.summary.contains("hello-dex"), "summary: {}", out.summary);

        let failing = tool
            .execute(json!({ "command": "exit 3" }))
            .await
            .expect("exit-code command must complete");
        assert!(
            failing.summary.contains("code 3"),
            "summary: {}",
            failing.summary
        );
    }

    #[tokio::test]
    async fn timeout_kills_long_command_promptly() {
        let tool = ExecuteTerminalTool;
        let started = Instant::now();
        let res = tool
            .execute(json!({
                "command": "Start-Sleep -Seconds 30",
                "timeout_ms": 300
            }))
            .await;
        assert!(res.is_err(), "long command must time out");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "timeout must be honored promptly: {:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn large_output_is_capped_not_unbounded() {
        let tool = ExecuteTerminalTool;
        let out = tool
            .execute(json!({
                "command": "[Console]::Out.Write(('x' * 2000000))"
            }))
            .await
            .expect("large output command must complete");
        let stdout = out
            .full_data
            .as_ref()
            .and_then(|d| d.get("stdout"))
            .and_then(|v| v.as_str())
            .expect("data.stdout present");
        assert!(
            stdout.len() <= MAX_STREAM_BYTES,
            "captured stdout must be capped at {MAX_STREAM_BYTES}, got {}",
            stdout.len()
        );
        assert_eq!(
            out.full_data
                .as_ref()
                .and_then(|d| d.get("stdout_truncated"))
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(
            out.summary.contains("truncated"),
            "summary must disclose truncation: {}",
            &out.summary[..out.summary.len().min(200)]
        );
    }

    #[tokio::test]
    async fn cancellation_aborts_running_command() {
        let token = crate::cancel::CancellationToken::new();
        let scoped_token = token.clone();
        let handle = tokio::spawn(async move {
            crate::cancel::scope(
                scoped_token,
                async {
                    ExecuteTerminalTool
                        .execute(json!({
                            "command": "Start-Sleep -Seconds 30",
                            "timeout_ms": 30000
                        }))
                        .await
                },
            )
            .await
        });
        // Let the command start, then cancel via the token.
        tokio::time::sleep(Duration::from_millis(400)).await;
        token.cancel();
        let res = tokio::time::timeout(Duration::from_secs(10), handle)
            .await
            .expect("cancelled command must return promptly")
            .expect("task panicked");
        assert!(res.is_err(), "cancelled command must error");
    }
}
