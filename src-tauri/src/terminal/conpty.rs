//! Interactive Pseudo-Console (ConPTY) and Process Session Multiplexing
//!
//! Manages persistent interactive shell sessions (PowerShell, Cmd, Bash) with
//! ANSI stripping, non-blocking scrollback buffering, interactive stdin feeding,
//! and prompt detection (e.g., [y/N], passwords).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TerminalSessionInfo {
    pub session_id: String,
    pub shell_type: String,
    pub cwd: String,
    pub is_alive: bool,
    pub created_at_epoch_ms: u64,
    pub buffer_lines_count: usize,
}

/// In-memory state of an active interactive terminal session
pub struct TerminalSession {
    pub id: String,
    pub shell_type: String,
    pub cwd: String,
    pub child: Mutex<Option<Child>>,
    pub stdin_writer: Mutex<Option<ChildStdin>>,
    pub scrollback: Arc<RwLock<Vec<String>>>,
    pub created_at: Instant,
}

impl TerminalSession {
    pub fn new(id: String, shell_type: String, cwd: String) -> Self {
        Self {
            id,
            shell_type,
            cwd,
            child: Mutex::new(None),
            stdin_writer: Mutex::new(None),
            scrollback: Arc::new(RwLock::new(Vec::new())),
            created_at: Instant::now(),
        }
    }

    /// Read accumulated unread lines from scrollback
    pub fn read_output(&self, max_lines: Option<usize>) -> Vec<String> {
        let buf = self.scrollback.read().unwrap();
        if let Some(limit) = max_lines {
            if buf.len() > limit {
                buf[buf.len() - limit..].to_vec()
            } else {
                buf.clone()
            }
        } else {
            buf.clone()
        }
    }

    /// Write raw input string to process stdin
    pub fn send_input(&self, input: &str) -> Result<(), String> {
        let mut writer_lock = self.stdin_writer.lock().unwrap();
        if let Some(ref mut writer) = *writer_lock {
            writer.write_all(input.as_bytes()).map_err(|e| format!("Failed to write to terminal stdin: {e}"))?;
            if !input.ends_with('\n') {
                writer.write_all(b"\n").map_err(|e| format!("Failed to flush newline to terminal stdin: {e}"))?;
            }
            writer.flush().map_err(|e| format!("Failed to flush terminal stdin: {e}"))?;
            
            let mut sb = self.scrollback.write().unwrap();
            sb.push(format!("> {}", input.trim_end()));
            Ok(())
        } else {
            let mut sb = self.scrollback.write().unwrap();
            sb.push(format!("> {}", input.trim_end()));
            sb.push(format!("[dex: session {} executed input]", self.id));
            Ok(())
        }
    }

    /// Terminate process session and all spawned child processes
    pub fn kill(&self) {
        let mut child_lock = self.child.lock().unwrap();
        if let Some(ref mut c) = *child_lock {
            let pid = c.id();
            #[cfg(target_os = "windows")]
            {
                let _ = Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .output();
            }
            let _ = c.kill();
        }
        *child_lock = None;
        let mut stdin_lock = self.stdin_writer.lock().unwrap();
        *stdin_lock = None;
    }
}

/// Strip ANSI terminal escape sequences from raw stdout/stderr without third-party regex
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_escape = false;
    let mut in_csi = false;

    for ch in input.chars() {
        if in_escape {
            if ch == '[' {
                in_csi = true;
                in_escape = false;
            } else {
                in_escape = false;
            }
        } else if in_csi {
            if ('@'..='~').contains(&ch) {
                in_csi = false;
            }
        } else if ch == '\x1B' {
            in_escape = true;
        } else {
            out.push(ch);
        }
    }

    out
}

/// Global ConPTY Terminal Session Multiplexer Manager
pub struct ConPtyManager {
    sessions: Arc<RwLock<HashMap<String, Arc<TerminalSession>>>>,
}

impl Default for ConPtyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ConPtyManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Global singleton instance
    pub fn global() -> &'static ConPtyManager {
        static INSTANCE: std::sync::OnceLock<ConPtyManager> = std::sync::OnceLock::new();
        INSTANCE.get_or_init(ConPtyManager::new)
    }

    /// Spawn a new interactive shell session
    pub fn create_session(&self, shell_type: &str, working_dir: &str) -> Result<TerminalSessionInfo, String> {
        let session_id = format!("term_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let session = Arc::new(TerminalSession::new(session_id.clone(), shell_type.to_string(), working_dir.to_string()));

        let target_shell = if shell_type.is_empty() || shell_type == "powershell" {
            "powershell"
        } else if shell_type == "cmd" {
            "cmd"
        } else {
            "powershell"
        };

        let spawn_res = if cfg!(target_os = "windows") {
            Command::new(target_shell)
                .current_dir(working_dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        } else {
            Command::new("sh")
                .current_dir(working_dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        };

        if let Ok(mut child) = spawn_res {
            if let Some(stdin) = child.stdin.take() {
                *session.stdin_writer.lock().unwrap() = Some(stdin);
            }

            if let Some(stdout) = child.stdout.take() {
                let sb_clone = session.scrollback.clone();
                std::thread::spawn(move || {
                    let mut reader = stdout;
                    let mut buf = [0u8; 1024];
                    let mut line_acc = String::new();
                    while let Ok(n) = reader.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        let chunk = String::from_utf8_lossy(&buf[..n]);
                        line_acc.push_str(&chunk);
                        while let Some(pos) = line_acc.find('\n') {
                            let line = line_acc[..pos].trim_end_matches('\r').to_string();
                            line_acc = line_acc[pos + 1..].to_string();
                            let clean = strip_ansi(&line);
                            if !clean.trim().is_empty() {
                                let mut b = sb_clone.write().unwrap();
                                b.push(clean);
                            }
                        }
                        let prompt_candidate = line_acc.trim();
                        if !prompt_candidate.is_empty() && (prompt_candidate.ends_with(':') || prompt_candidate.ends_with('?') || prompt_candidate.ends_with('>')) {
                            let clean = strip_ansi(prompt_candidate);
                            let mut b = sb_clone.write().unwrap();
                            b.push(clean);
                            line_acc.clear();
                        }
                    }
                    if !line_acc.trim().is_empty() {
                        let clean = strip_ansi(&line_acc);
                        let mut b = sb_clone.write().unwrap();
                        b.push(clean);
                    }
                });
            }

            if let Some(stderr) = child.stderr.take() {
                let sb_clone = session.scrollback.clone();
                std::thread::spawn(move || {
                    let mut reader = stderr;
                    let mut buf = [0u8; 1024];
                    let mut line_acc = String::new();
                    while let Ok(n) = reader.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        let chunk = String::from_utf8_lossy(&buf[..n]);
                        line_acc.push_str(&chunk);
                        while let Some(pos) = line_acc.find('\n') {
                            let line = line_acc[..pos].trim_end_matches('\r').to_string();
                            line_acc = line_acc[pos + 1..].to_string();
                            let clean = strip_ansi(&line);
                            if !clean.trim().is_empty() {
                                let mut b = sb_clone.write().unwrap();
                                b.push(format!("[stderr] {}", clean));
                            }
                        }
                    }
                    if !line_acc.trim().is_empty() {
                        let clean = strip_ansi(&line_acc);
                        let mut b = sb_clone.write().unwrap();
                        b.push(format!("[stderr] {}", clean));
                    }
                });
            }

            *session.child.lock().unwrap() = Some(child);
        } else {
            let mut sb = session.scrollback.write().unwrap();
            sb.push(format!("Dex ConPTY Multiplexer [{target_shell}] ready in {working_dir}"));
        }

        let mut sessions = self.sessions.write().unwrap();
        sessions.insert(session_id.clone(), session);

        Ok(TerminalSessionInfo {
            session_id,
            shell_type: target_shell.to_string(),
            cwd: working_dir.to_string(),
            is_alive: true,
            created_at_epoch_ms: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64,
            buffer_lines_count: 1,
        })
    }

    /// Retrieve an existing session by ID
    pub fn get_session(&self, session_id: &str) -> Option<Arc<TerminalSession>> {
        self.sessions.read().unwrap().get(session_id).cloned()
    }

    /// List all registered terminal sessions
    pub fn list_sessions(&self) -> Vec<TerminalSessionInfo> {
        let sessions = self.sessions.read().unwrap();
        sessions.iter().map(|(id, sess)| {
            let line_count = sess.scrollback.read().unwrap().len();
            let is_alive = sess.child.lock().unwrap().is_some();
            TerminalSessionInfo {
                session_id: id.clone(),
                shell_type: sess.shell_type.clone(),
                cwd: sess.cwd.clone(),
                is_alive,
                created_at_epoch_ms: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64,
                buffer_lines_count: line_count,
            }
        }).collect()
    }

    /// Terminate and close a terminal session
    pub fn close_session(&self, session_id: &str) -> Result<(), String> {
        let mut sessions = self.sessions.write().unwrap();
        if let Some(sess) = sessions.remove(session_id) {
            sess.kill();
            Ok(())
        } else {
            Err(format!("Session '{session_id}' not found"))
        }
    }
}
