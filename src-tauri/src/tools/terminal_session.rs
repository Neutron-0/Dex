//! Interactive ConPTY Terminal Session Tools

use crate::terminal::conpty::ConPtyManager;
use crate::tools::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;

pub struct TerminalSessionCreateTool;

#[async_trait]
impl Tool for TerminalSessionCreateTool {
    fn id(&self) -> &'static str {
        "terminal_create_session"
    }

    fn name(&self) -> &'static str {
        "Terminal Create Session"
    }

    fn description(&self) -> &'static str {
        "Spawn a persistent, interactive terminal shell session (powershell, cmd, bash) for running continuous workflows."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "shell_type": {
                    "type": "string",
                    "enum": ["powershell", "cmd", "bash"],
                    "description": "Shell type to spawn (default: powershell)"
                },
                "cwd": {
                    "type": "string",
                    "description": "Working directory for the shell session"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let shell_type = arguments.get("shell_type").and_then(|v| v.as_str()).unwrap_or("powershell");
        let cwd = arguments.get("cwd").and_then(|v| v.as_str()).unwrap_or(".");

        let mgr = ConPtyManager::global();
        match mgr.create_session(shell_type, cwd) {
            Ok(info) => Ok(ToolOutput::with_data(
                format!("Created terminal session '{}' ({})", info.session_id, info.shell_type),
                json!({
                    "session_id": info.session_id,
                    "shell_type": info.shell_type,
                    "cwd": info.cwd,
                    "is_alive": info.is_alive
                }),
            )),
            Err(e) => Err(ToolError::ExecutionFailed(e)),
        }
    }
}

pub struct TerminalSessionSendTool;

#[async_trait]
impl Tool for TerminalSessionSendTool {
    fn id(&self) -> &'static str {
        "terminal_send_input"
    }

    fn name(&self) -> &'static str {
        "Terminal Send Input"
    }

    fn description(&self) -> &'static str {
        "Send commands or interactive responses (e.g. 'y\\n', 'npm test') to a running persistent terminal session."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["session_id", "input"],
            "properties": {
                "session_id": {
                    "type": "string",
                    "description": "ID of the target terminal session"
                },
                "input": {
                    "type": "string",
                    "description": "Input text or command to send to terminal stdin"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let session_id = arguments.get("session_id").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'session_id'".to_string())
        })?;
        let input = arguments.get("input").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'input'".to_string())
        })?;

        let mgr = ConPtyManager::global();
        let session = mgr.get_session(session_id).ok_or_else(|| {
            ToolError::ExecutionFailed(format!("Terminal session '{session_id}' not found"))
        })?;

        session.send_input(input).map_err(ToolError::ExecutionFailed)?;

        Ok(ToolOutput::with_data(
            format!("Sent input to terminal session '{session_id}'"),
            json!({
                "session_id": session_id,
                "status": "input_sent",
                "input_length": input.len()
            }),
        ))
    }
}

pub struct TerminalSessionReadTool;

#[async_trait]
impl Tool for TerminalSessionReadTool {
    fn id(&self) -> &'static str {
        "terminal_read_output"
    }

    fn name(&self) -> &'static str {
        "Terminal Read Output"
    }

    fn description(&self) -> &'static str {
        "Read recent scrollback output lines from an active interactive terminal session."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["session_id"],
            "properties": {
                "session_id": {
                    "type": "string",
                    "description": "ID of the target terminal session"
                },
                "max_lines": {
                    "type": "integer",
                    "description": "Maximum number of recent output lines to retrieve (default: 50)"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let session_id = arguments.get("session_id").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'session_id'".to_string())
        })?;
        let max_lines = arguments.get("max_lines").and_then(|v| v.as_u64()).map(|v| v as usize).unwrap_or(50);

        let mgr = ConPtyManager::global();
        let session = mgr.get_session(session_id).ok_or_else(|| {
            ToolError::ExecutionFailed(format!("Terminal session '{session_id}' not found"))
        })?;

        let lines = session.read_output(Some(max_lines));

        Ok(ToolOutput::with_data(
            format!("Read {} lines from terminal session '{session_id}'", lines.len()),
            json!({
                "session_id": session_id,
                "line_count": lines.len(),
                "output": lines.join("\n"),
                "lines": lines
            }),
        ))
    }
}

pub struct TerminalSessionCloseTool;

#[async_trait]
impl Tool for TerminalSessionCloseTool {
    fn id(&self) -> &'static str {
        "terminal_close_session"
    }

    fn name(&self) -> &'static str {
        "Terminal Close Session"
    }

    fn description(&self) -> &'static str {
        "Terminate and close an active persistent terminal session."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["session_id"],
            "properties": {
                "session_id": {
                    "type": "string",
                    "description": "ID of the target terminal session to terminate"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, arguments: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let session_id = arguments.get("session_id").and_then(|v| v.as_str()).ok_or_else(|| {
            ToolError::InvalidArguments("Missing required 'session_id'".to_string())
        })?;

        let mgr = ConPtyManager::global();
        mgr.close_session(session_id).map_err(ToolError::ExecutionFailed)?;

        Ok(ToolOutput::with_data(
            format!("Closed terminal session '{session_id}'"),
            json!({
                "session_id": session_id,
                "status": "terminated"
            }),
        ))
    }
}
