//! Model Context Protocol (MCP) Persistent Stdio Client & ToolRegistry Adapter.
//!
//! - Persistent stdio sessions per enabled server (`McpSessionManager::shared()`).
//! - Per-request timeout (default 15s) using channel `recv_timeout`; kills hung
//!   servers on timeout instead of blocking indefinitely.
//! - Captures `stderr` in a bounded ring buffer and surfaces it in errors.
//! - Exposes each server tool with its own name (`mcp_<server>_<tool>`),
//!   description, and `inputSchema`, gated behind Tier-3 approval.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::state::settings::McpServerConfig;
use crate::tools::{Tool, ToolCategory, ToolDefinition, ToolError, ToolOutput};

const DEFAULT_MCP_TIMEOUT_SECS: u64 = 15;
const MAX_STDERR_LINES: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolSpec {
    pub server_name: String,
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

struct McpSession {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    stderr_buf: Arc<Mutex<VecDeque<String>>>,
    next_id: AtomicI64,
    cached_tools: Vec<McpToolSpec>,
}

impl McpSession {
    fn spawn(cfg: &McpServerConfig, timeout: Duration) -> Result<Self, String> {
        if cfg.command.trim().is_empty() {
            return Err("MCP server command cannot be empty".to_string());
        }

        let mut cmd = Command::new(cfg.command.trim());
        cmd.args(&cfg.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn MCP server '{}': {e}", cfg.name))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "MCP server stdin unavailable".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "MCP server stdout unavailable".to_string())?;
        let stderr = child.stderr.take();

        let (tx, rx) = mpsc::channel::<Value>();
        std::thread::Builder::new()
            .name(format!("mcp-stdout-{}", cfg.name))
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                        if tx.send(val).is_err() {
                            break;
                        }
                    }
                }
            })
            .map_err(|e| format!("Failed to spawn MCP stdout reader: {e}"))?;

        let stderr_buf = Arc::new(Mutex::new(VecDeque::with_capacity(MAX_STDERR_LINES)));
        if let Some(se) = stderr {
            let buf_clone = Arc::clone(&stderr_buf);
            let _ = std::thread::Builder::new()
                .name(format!("mcp-stderr-{}", cfg.name))
                .spawn(move || {
                    let reader = BufReader::new(se);
                    for line in reader.lines().map_while(Result::ok) {
                        let mut g = buf_clone.lock().unwrap_or_else(|e| e.into_inner());
                        if g.len() >= MAX_STDERR_LINES {
                            g.pop_front();
                        }
                        g.push_back(line);
                    }
                });
        }

        let mut session = Self {
            child,
            stdin,
            rx,
            stderr_buf,
            next_id: AtomicI64::new(1),
            cached_tools: Vec::new(),
        };

        // Handshake
        let _ = session.request(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "Dex", "version": "0.3.0" }
            }),
            timeout,
        )?;
        let notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        writeln!(session.stdin, "{notif}").map_err(|e| format!("MCP write failed: {e}"))?;
        let _ = session.stdin.flush();

        Ok(session)
    }

    fn recent_stderr(&self) -> String {
        let g = self.stderr_buf.lock().unwrap_or_else(|e| e.into_inner());
        g.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        writeln!(self.stdin, "{req}").map_err(|e| format!("MCP write failed: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("MCP flush failed: {e}"))?;

        let deadline = std::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                let se = self.recent_stderr();
                return Err(format!(
                    "MCP request '{method}' timed out after {}s{}",
                    timeout.as_secs(),
                    if se.is_empty() {
                        String::new()
                    } else {
                        format!("; stderr: {se}")
                    }
                ));
            }
            match self.rx.recv_timeout(remaining) {
                Ok(msg) => {
                    if msg.get("id").and_then(|v| v.as_i64()) == Some(id) {
                        if let Some(err) = msg.get("error") {
                            let se = self.recent_stderr();
                            return Err(format!(
                                "MCP error: {err}{}",
                                if se.is_empty() {
                                    String::new()
                                } else {
                                    format!("; stderr: {se}")
                                }
                            ));
                        }
                        return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
                    }
                }
                Err(_) => {
                    let se = self.recent_stderr();
                    return Err(format!(
                        "MCP request '{method}' timed out or closed stdout{}",
                        if se.is_empty() {
                            String::new()
                        } else {
                            format!("; stderr: {se}")
                        }
                    ));
                }
            }
        }
    }
}

impl Drop for McpSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct McpSessionManager {
    sessions: Mutex<HashMap<String, McpSession>>,
    timeout: Duration,
}

static MCP_MANAGER: OnceLock<McpSessionManager> = OnceLock::new();

impl McpSessionManager {
    pub fn shared() -> &'static Self {
        MCP_MANAGER.get_or_init(|| Self::with_timeout(Duration::from_secs(DEFAULT_MCP_TIMEOUT_SECS)))
    }

    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            timeout,
        }
    }

    fn ensure_session<'a>(
        sessions: &'a mut HashMap<String, McpSession>,
        cfg: &McpServerConfig,
        timeout: Duration,
    ) -> Result<&'a mut McpSession, String> {
        let key = cfg.name.to_lowercase();
        let needs_respawn = match sessions.get_mut(&key) {
            Some(s) => !s.is_alive(),
            None => true,
        };
        if needs_respawn {
            sessions.remove(&key);
            let s = McpSession::spawn(cfg, timeout)?;
            sessions.insert(key.clone(), s);
        }
        Ok(sessions.get_mut(&key).expect("inserted above"))
    }

    pub fn list_tools(&self, cfg: &McpServerConfig) -> Result<Vec<McpToolSpec>, String> {
        let key = cfg.name.to_lowercase();
        let mut guard = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let timeout = self.timeout;
        let session = Self::ensure_session(&mut guard, cfg, timeout)?;
        if !session.cached_tools.is_empty() {
            return Ok(session.cached_tools.clone());
        }
        let res = match session.request("tools/list", json!({}), timeout) {
            Ok(v) => v,
            Err(e) => {
                guard.remove(&key);
                return Err(e);
            }
        };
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
        session.cached_tools = out.clone();
        Ok(out)
    }

    pub fn call_tool(
        &self,
        cfg: &McpServerConfig,
        tool_name: &str,
        args: Value,
    ) -> Result<String, String> {
        let key = cfg.name.to_lowercase();
        let mut guard = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let timeout = self.timeout;
        let session = Self::ensure_session(&mut guard, cfg, timeout)?;
        let res = match session.request(
            "tools/call",
            json!({
                "name": tool_name,
                "arguments": args
            }),
            timeout,
        ) {
            Ok(v) => v,
            Err(e) => {
                guard.remove(&key);
                return Err(e);
            }
        };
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

    pub fn get_stderr(&self, server_name: &str) -> String {
        let guard = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .get(&server_name.to_lowercase())
            .map(|s| s.recent_stderr())
            .unwrap_or_default()
    }

    pub fn close_all(&self) {
        let mut guard = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }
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

    pub fn list_tools(cfg: &McpServerConfig) -> Result<Vec<McpToolSpec>, String> {
        McpSessionManager::shared().list_tools(cfg)
    }

    pub fn call_tool(cfg: &McpServerConfig, tool_name: &str, args: Value) -> Result<String, String> {
        McpSessionManager::shared().call_tool(cfg, tool_name, args)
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

/// Discover tools from all enabled configured MCP servers as `ToolDefinition`s
/// filtered by relevance to `goal` (when provided).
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

/// Filter discovered MCP tools by keyword relevance to `goal` and convert them
/// into individual `ToolDefinition`s with `requires_approval: true`.
pub fn relevant_mcp_tool_definitions(
    specs: &[McpToolSpec],
    goal: &str,
) -> Vec<(ToolDefinition, McpToolSpec)> {
    let g = goal.to_lowercase();
    let words: Vec<&str> = g.split_whitespace().filter(|w| w.len() >= 3).collect();
    specs
        .iter()
        .filter(|s| {
            if g.contains("mcp") {
                return true;
            }
            let hay = format!("{} {} {}", s.server_name, s.name, s.description).to_lowercase();
            words.iter().any(|w| hay.contains(w))
        })
        .map(|s| {
            let def = ToolDefinition {
                id: McpClient::qualified_tool_id(&s.server_name, &s.name),
                name: format!("{}: {}", s.server_name, s.name),
                description: format!("[MCP:{}] {}", s.server_name, s.description),
                category: ToolCategory::System,
                input_schema: s.input_schema.clone(),
                requires_approval: true,
            };
            (def, s.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_call_tool_enforces_approval_and_relevance_filtering() {
        assert_eq!(
            McpClient::qualified_tool_id("file-system", "write-file"),
            "mcp_file_system_write_file"
        );
        let tool = McpCallTool;
        assert!(tool.requires_approval(&json!({ "server_name": "fs", "tool_name": "write" })));

        let specs = vec![
            McpToolSpec {
                server_name: "notes".into(),
                name: "search_notes".into(),
                description: "Search markdown notes".into(),
                input_schema: json!({ "type": "object" }),
            },
            McpToolSpec {
                server_name: "db".into(),
                name: "query_sql".into(),
                description: "Run SQL query".into(),
                input_schema: json!({ "type": "object" }),
            },
        ];
        let matched = relevant_mcp_tool_definitions(&specs, "search my notes for meeting");
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].0.id, "mcp_notes_search_notes");
        assert!(matched[0].0.requires_approval);
    }

    #[test]
    fn mcp_session_times_out_and_captures_stderr() {
        let mgr = McpSessionManager::with_timeout(Duration::from_millis(1800));
        let cfg = McpServerConfig {
            name: "hung_test".into(),
            #[cfg(target_os = "windows")]
            command: "powershell".into(),
            #[cfg(target_os = "windows")]
            args: vec![
                "-NoProfile".into(),
                "-Command".into(),
                "[Console]::Error.WriteLine('mcp stderr marker'); Start-Sleep -Seconds 5".into(),
            ],
            #[cfg(not(target_os = "windows"))]
            command: "sh".into(),
            #[cfg(not(target_os = "windows"))]
            args: vec!["-c".into(), "echo 'mcp stderr marker' >&2; sleep 5".into()],
            enabled: true,
        };
        let err = mgr.list_tools(&cfg).unwrap_err();
        assert!(err.contains("timed out"), "expected timeout error, got: {err}");
        assert!(
            err.contains("mcp stderr marker"),
            "expected captured stderr in error, got: {err}"
        );
    }
}
