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

    /// True only while the spawned shell is still running. A session whose
    /// spawn failed (no child) or whose shell exited reports false — the
    /// same reap-check `list_sessions` uses.
    pub fn is_alive(&self) -> bool {
        let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
        match child.as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Read accumulated unread lines from scrollback
    pub fn read_output(&self, max_lines: Option<usize>) -> Vec<String> {
        let buf = self.scrollback.read().unwrap_or_else(|e| e.into_inner());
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
        // Bound a single write (and its scrollback echo): an unbounded
        // paste would block on the pipe and bloat the retained line.
        const MAX_INPUT_BYTES: usize = 32 * 1024;
        if input.len() > MAX_INPUT_BYTES {
            return Err(format!(
                "Terminal input too large ({} bytes, max {MAX_INPUT_BYTES})",
                input.len()
            ));
        }
        let mut writer_lock = self.stdin_writer.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut writer) = *writer_lock {
            writer.write_all(input.as_bytes()).map_err(|e| format!("Failed to write to terminal stdin: {e}"))?;
            if !input.ends_with('\n') {
                writer.write_all(b"\n").map_err(|e| format!("Failed to flush newline to terminal stdin: {e}"))?;
            }
            writer.flush().map_err(|e| format!("Failed to flush terminal stdin: {e}"))?;
            
            let mut sb = self.scrollback.write().unwrap_or_else(|e| e.into_inner());
            push_capped(&mut sb, format!("> {}", input.trim_end()));
            Ok(())
        } else {
            // No live shell stdin (dead or never-spawned session). Previously
            // this returned fake success and echoed the input into scrollback
            // as if it had run.
            Err(format!(
                "Terminal session {} has no running shell (stdin closed)",
                self.id
            ))
        }
    }

    /// Terminate process session and all spawned child processes
    pub fn kill(&self) {
        let mut child_lock = self.child.lock().unwrap_or_else(|e| e.into_inner());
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
        let mut stdin_lock = self.stdin_writer.lock().unwrap_or_else(|e| e.into_inner());
        *stdin_lock = None;
    }
}

/// Push a line into scrollback, capping retained lines so a verbose or
/// runaway shell cannot grow memory without bound.
fn push_capped(buf: &mut Vec<String>, line: String) {
    const MAX_SCROLLBACK_LINES: usize = 1000;
    buf.push(line);
    if buf.len() > MAX_SCROLLBACK_LINES {
        buf.drain(..buf.len() - MAX_SCROLLBACK_LINES);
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

/// Hard cap on concurrent interactive shells. Each session is a real
/// PowerShell/cmd process (~tens of MB); without a cap a looping plan could
/// spawn processes until the machine is exhausted.
pub const MAX_TERMINAL_SESSIONS: usize = 8;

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
        // Reap dead sessions first (their scrollback/process handles would
        // otherwise accumulate forever), then enforce the session cap
        // before paying for a spawn. The authoritative check is repeated
        // at insert time to cover concurrent creates.
        {
            let mut sessions = self.sessions.write().unwrap_or_else(|e| e.into_inner());
            sessions.retain(|_, sess| sess.is_alive());
            if sessions.len() >= MAX_TERMINAL_SESSIONS {
                return Err(format!(
                    "Terminal session limit reached ({MAX_TERMINAL_SESSIONS}). Close a session before creating a new one."
                ));
            }
        }

        let session_id = format!("term_{}", uuid::Uuid::new_v4().simple());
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

        match spawn_res {
            Ok(mut child) => {
            if let Some(stdin) = child.stdin.take() {
                *session.stdin_writer.lock().unwrap_or_else(|e| e.into_inner()) = Some(stdin);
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
                        if line_acc.len() > 8192 {
                            let mut start = line_acc.len() - 8192;
                            while start < line_acc.len() && !line_acc.is_char_boundary(start) {
                                start += 1;
                            }
                            line_acc.drain(..start);
                        }
                        while let Some(pos) = line_acc.find('\n') {
                            let line = line_acc[..pos].trim_end_matches('\r').to_string();
                            line_acc = line_acc[pos + 1..].to_string();
                            let clean = strip_ansi(&line);
                            if !clean.trim().is_empty() {
                                let mut b = sb_clone.write().unwrap_or_else(|e| e.into_inner());
                                push_capped(&mut b, clean);
                            }
                        }
                        let prompt_candidate = line_acc.trim();
                        if !prompt_candidate.is_empty() && (prompt_candidate.ends_with(':') || prompt_candidate.ends_with('?') || prompt_candidate.ends_with('>')) {
                            let clean = strip_ansi(prompt_candidate);
                            let mut b = sb_clone.write().unwrap_or_else(|e| e.into_inner());
                            push_capped(&mut b, clean);
                            line_acc.clear();
                        }
                    }
                    if !line_acc.trim().is_empty() {
                        let clean = strip_ansi(&line_acc);
                        let mut b = sb_clone.write().unwrap_or_else(|e| e.into_inner());
                        push_capped(&mut b, clean);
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
                        if line_acc.len() > 8192 {
                            let mut start = line_acc.len() - 8192;
                            while start < line_acc.len() && !line_acc.is_char_boundary(start) {
                                start += 1;
                            }
                            line_acc.drain(..start);
                        }
                        while let Some(pos) = line_acc.find('\n') {
                            let line = line_acc[..pos].trim_end_matches('\r').to_string();
                            line_acc = line_acc[pos + 1..].to_string();
                            let clean = strip_ansi(&line);
                            if !clean.trim().is_empty() {
                                let mut b = sb_clone.write().unwrap_or_else(|e| e.into_inner());
                                push_capped(&mut b, format!("[stderr] {}", clean));
                            }
                        }
                    }
                    if !line_acc.trim().is_empty() {
                        let clean = strip_ansi(&line_acc);
                        let mut b = sb_clone.write().unwrap_or_else(|e| e.into_inner());
                        push_capped(&mut b, format!("[stderr] {}", clean));
                    }
                });
            }

            *session.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
            }
            Err(e) => {
                // A failed spawn (bad shell, missing cwd) must surface as
                // an error, not a "ready" session that reports
                // is_alive=true with no process behind it.
                return Err(format!(
                    "Failed to spawn shell '{target_shell}' in '{working_dir}': {e}"
                ));
            }
        }

        // Insert under the map lock and enforce the cap authoritatively, so
        // concurrent creates cannot slip past the pre-spawn check. On
        // refusal the just-spawned shell is killed outside the lock (a
        // dropped Child handle would orphan the process, not stop it).
        let refused = {
            let mut sessions = self.sessions.write().unwrap_or_else(|e| e.into_inner());
            sessions.insert(session_id.clone(), session);
            if sessions.len() > MAX_TERMINAL_SESSIONS {
                sessions.remove(&session_id)
            } else {
                None
            }
        };
        if let Some(orphan) = refused {
            orphan.kill();
            return Err(format!(
                "Terminal session limit reached ({MAX_TERMINAL_SESSIONS}). Close a session before creating a new one."
            ));
        }

        Ok(TerminalSessionInfo {
            session_id,
            shell_type: target_shell.to_string(),
            cwd: working_dir.to_string(),
            is_alive: true,
            created_at_epoch_ms: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
            buffer_lines_count: 1,
        })
    }

    /// Retrieve an existing session by ID
    pub fn get_session(&self, session_id: &str) -> Option<Arc<TerminalSession>> {
        self.sessions.read().unwrap_or_else(|e| e.into_inner()).get(session_id).cloned()
    }

    /// List all registered terminal sessions
    pub fn list_sessions(&self) -> Vec<TerminalSessionInfo> {
        let sessions = self.sessions.read().unwrap_or_else(|e| e.into_inner());
        sessions.iter().map(|(id, sess)| {
            let line_count = sess.scrollback.read().unwrap_or_else(|e| e.into_inner()).len();
            let is_alive = sess.is_alive();
            TerminalSessionInfo {
                session_id: id.clone(),
                shell_type: sess.shell_type.clone(),
                cwd: sess.cwd.clone(),
                is_alive,
                created_at_epoch_ms: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
                buffer_lines_count: line_count,
            }
        }).collect()
    }

    /// Terminate and close a terminal session
    pub fn close_session(&self, session_id: &str) -> Result<(), String> {
        // Remove under the map lock, then kill WITHOUT holding it —
        // kill() runs blocking taskkill and must not stall list/get/create.
        let sess = {
            let mut sessions = self.sessions.write().unwrap_or_else(|e| e.into_inner());
            sessions.remove(session_id)
        };
        if let Some(sess) = sess {
            sess.kill();
            Ok(())
        } else {
            Err(format!("Session '{session_id}' not found"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager_with_dead_sessions(n: usize) -> ConPtyManager {
        let mgr = ConPtyManager::new();
        {
            let mut sessions = mgr.sessions.write().unwrap();
            for i in 0..n {
                // No child spawned → is_alive() == false (dead).
                let sess = Arc::new(TerminalSession::new(
                    format!("dead_{i}"),
                    "cmd".to_string(),
                    std::env::temp_dir().to_string_lossy().to_string(),
                ));
                sessions.insert(format!("dead_{i}"), sess);
            }
        }
        mgr
    }

    #[test]
    fn create_reaps_dead_sessions() {
        let mgr = manager_with_dead_sessions(3);
        let info = mgr
            .create_session("cmd", &std::env::temp_dir().to_string_lossy())
            .expect("create after reap must succeed");
        let listed = mgr.list_sessions();
        assert_eq!(listed.len(), 1, "dead sessions must be reaped on create");
        assert_eq!(listed[0].session_id, info.session_id);
        mgr.close_session(&info.session_id).expect("cleanup");
    }

    #[test]
    fn session_cap_refuses_beyond_max() {
        let mgr = ConPtyManager::new();
        let cwd = std::env::temp_dir().to_string_lossy().to_string();
        let mut ids = Vec::new();
        for _ in 0..MAX_TERMINAL_SESSIONS {
            let info = mgr
                .create_session("cmd", &cwd)
                .expect("create within cap must succeed");
            ids.push(info.session_id);
        }
        let err = mgr
            .create_session("cmd", &cwd)
            .expect_err("create beyond cap must be refused");
        assert!(err.contains("limit"), "unexpected error: {err}");
        assert_eq!(mgr.list_sessions().len(), MAX_TERMINAL_SESSIONS);
        for id in &ids {
            let _ = mgr.close_session(id);
        }
    }
}
