//! Model Context Protocol (MCP) stdio client & ToolRegistry adapter.
//!
//! Configured local stdio MCP servers (`AppSettings.mcp_servers`) can be
//! discovered via `list_mcp_tools` and invoked via `McpCallTool` (`mcp_call`).
//! Every MCP tool invocation requires explicit approval (`requires_approval = true`).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use crate::state::settings::McpServerConfig;
use crate::tools::{Tool, ToolCategory, ToolError, ToolOutput};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolSpec {
    pub server_name: String,
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

pub struct McpClient;

impl McpClient {
    fn sanitize_id_part(s: &str) -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect()
    }

    pub fn qualified_tool_id(server_name: &str, tool_name: &str) -> String {
        format!(
            "mcp_{}_{}",
            Self::sanitize_id_part(server_name),
            Self::sanitize_id_part(tool_name)
        )
    }

    fn run_jsonrpc_session(
        cfg: &McpServerConfig,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        if cfg.command.trim().is_empty() {
            return Err("MCP server command cannot be empty".to_string());
        }

        let mut cmd = Command::new(cfg.command.trim());
        cmd.args(&cfg.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn MCP server '{}': {e}", cfg.name))?;

        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| "MCP server stdin unavailable".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "MCP server stdout unavailable".to_string())?;

        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "Dex", "version": "0.3.0" }
            }
        });
        writeln!(stdin, "{init_req}").map_err(|e| format!("MCP write failed: {e}"))?;

        let init_notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        writeln!(stdin, "{init_notif}").map_err(|e| format!("MCP write failed: {e}"))?;

        let req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": method,
            "params": params
        });
        writeln!(stdin, "{req}").map_err(|e| format!("MCP write failed: {e}"))?;
        let _ = stdin.flush();
        drop(stdin);

        let reader = BufReader::new(stdout);
        let mut target_result: Option<Result<Value, String>> = None;
        for line_res in reader.lines() {
            let Ok(line) = line_res else { break };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(msg) = serde_json::from_str::<Value>(trimmed) {
                if msg.get("id").and_then(|v| v.as_i64()) == Some(2) {
                    if let Some(err) = msg.get("error") {
                        target_result = Some(Err(format!("MCP error: {err}")));
                    } else {
                        target_result = Some(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                    }
                    break;
                }
            }
        }

        let _ = child.kill();
        let _ = child.wait();

        target_result.unwrap_or_else(|| {
            Err(format!(
                "MCP server '{}' closed stdout without responding to '{method}'",
                cfg.name
            ))
        })
    }

    pub fn list_tools(cfg: &McpServerConfig) -> Result<Vec<McpToolSpec>, String> {
        let res = Self::run_jsonrpc_session(cfg, "tools/list", json!({}))?;
        let arr = res["tools"]
            .as_array()
            .ok_or_else(|| "MCP tools/list response missing 'tools' array".to_string())?;
        let mut out = Vec::new();
        for t in arr {
            let Some(name) = t["name"].as_str() else {
                continue;
            };
            out.push(McpToolSpec {
                server_name: cfg.name.clone(),
                name: name.to_string(),
                description: t["description"]
                    .as_str()
                    .unwrap_or("External MCP tool")
                    .to_string(),
                input_schema: t
                    .get("inputSchema")
                    .cloned()
                    .unwrap_or_else(|| json!({ "type": "object", "properties": {} })),
            });
        }
        Ok(out)
    }

    pub fn call_tool(cfg: &McpServerConfig, tool_name: &str, args: Value) -> Result<String, String> {
        let res = Self::run_jsonrpc_session(
            cfg,
            "tools/call",
            json!({
                "name": tool_name,
                "arguments": args
            }),
        )?;
        if res["isError"].as_bool() == Some(true) {
            return Err(format!("MCP tool '{tool_name}' returned error: {res}"));
        }
        if let Some(content) = res["content"].as_array() {
            let texts: Vec<String> = content
                .iter()
                .filter_map(|c| c["text"].as_str().map(|s| s.to_string()))
                .collect();
            if !texts.is_empty() {
                return Ok(texts.join("\n"));
            }
        }
        Ok(res.to_string())
    }
}

/// Built-in MCP gateway tool that invokes any configured stdio MCP server tool
/// under Tier 3 approval rules.
pub struct McpCallTool;

#[async_trait]
impl Tool for McpCallTool {
    fn id(&self) -> &'static str {
        "mcp_call"
    }

    fn name(&self) -> &'static str {
        "Call MCP Tool"
    }

    fn description(&self) -> &'static str {
        "Invoke a tool exposed by a configured local stdio MCP server (requires approval)."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "server_name": { "type": "string", "description": "Configured MCP server name" },
                "tool_name": { "type": "string", "description": "MCP tool name" },
                "arguments": { "type": "object", "description": "Tool arguments object" }
            },
            "required": ["server_name", "tool_name"]
        })
    }

    fn requires_approval(&self, _args: &Value) -> bool {
        // Every external MCP tool invocation requires explicit approval.
        true
    }

    async fn execute(&self, arguments: Value) -> Result<ToolOutput, ToolError> {
        let server_name = arguments["server_name"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'server_name'".into()))?;
        let tool_name = arguments["tool_name"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'tool_name'".into()))?
            .to_string();
        let tool_args = arguments
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let settings = crate::state::settings::load_settings();
        let cfg = settings
            .mcp_servers
            .into_iter()
            .find(|s| s.enabled && s.name.eq_ignore_ascii_case(server_name))
            .ok_or_else(|| {
                ToolError::NotFound(format!(
                    "Enabled MCP server '{server_name}' not found in Settings"
                ))
            })?;

        let out =
            tokio::task::spawn_blocking(move || McpClient::call_tool(&cfg, &tool_name, tool_args))
                .await
                .map_err(|e| ToolError::ExecutionFailed(format!("MCP worker panicked: {e}")))?
                .map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(out))
    }
}

/// Discover tools from all enabled configured MCP servers.
pub fn discover_configured_mcp_tools(servers: &[McpServerConfig]) -> Vec<McpToolSpec> {
    let mut discovered = Vec::new();
    for srv in servers
        .iter()
        .filter(|s| s.enabled && !s.command.trim().is_empty())
    {
        match McpClient::list_tools(srv) {
            Ok(specs) => discovered.extend(specs),
            Err(e) => {
                log::warn!(
                    target: "mcp",
                    "Failed to list tools from MCP server '{}': {e}",
                    srv.name
                );
            }
        }
    }
    discovered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_call_tool_enforces_approval_and_qualified_id() {
        assert_eq!(
            McpClient::qualified_tool_id("file-system", "write-file"),
            "mcp_file_system_write_file"
        );
        let tool = McpCallTool;
        assert!(tool.requires_approval(&json!({ "server_name": "fs", "tool_name": "write" })));
        let mut reg = crate::tools::ToolRegistry::new();
        reg.register(std::sync::Arc::new(McpCallTool));
        let def = reg
            .list_definitions()
            .into_iter()
            .find(|d| d.id == "mcp_call")
            .unwrap();
        assert!(def.requires_approval);
    }
}
