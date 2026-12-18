//! Claude Code External Agent Adapter
//!
//! Gathers evidence from local Claude Code CLI sessions (process presence,
//! incremental ~/.claude log markers) obeying the strict minimal Data Contract.

use super::adapter::{AgentAdapter, AgentError};
use super::tailer::LogTailer;
use super::types::{AdapterDataContract, AgentInstallation, AgentType, Evidence, EvidenceSource};
use chrono::{Duration as ChronoDuration, Utc};
use std::path::PathBuf;
use std::time::Duration;
use sysinfo::System;

pub struct ClaudeCodeAdapter {
    system: System,
    log_tailer: Option<LogTailer>,
    log_path: Option<PathBuf>,
}

impl ClaudeCodeAdapter {
    pub fn new() -> Self {
        let mut adapter = Self {
            system: System::new(),
            log_tailer: None,
            log_path: None,
        };
        adapter.init_log_path();
        adapter
    }

    /// Resolve the current Claude log target (pure; no state change).
    /// `history.jsonl` is deliberately NOT a candidate: it is the user's
    /// prompt history, and scanning prompt text for done/thinking/confirm
    /// keywords fabricated Completed/Waiting states from user prose (and
    /// violated the adapter's own full_prompt prohibition).
    fn resolve_log_target() -> Option<PathBuf> {
        let home = dirs::home_dir()?;
        let claude_dir = home.join(".claude");
        if !claude_dir.exists() {
            return None;
        }
        let daemon_log = claude_dir.join("daemon.log");
        if daemon_log.exists() {
            return Some(daemon_log);
        }
        let logs_dir = claude_dir.join("logs");
        if !logs_dir.exists() {
            return None;
        }
        // Newest .log file only (declared contract), mtime-descending.
        let entries = std::fs::read_dir(&logs_dir).ok()?;
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|de| de.path()))
            .filter(|p| {
                p.is_file()
                    && p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
            })
            .collect();
        files.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
        files.pop()
    }

    fn init_log_path(&mut self) {
        if let Some(log_file) = Self::resolve_log_target() {
            self.log_tailer = Some(LogTailer::new(&log_file));
            self.log_path = Some(log_file);
        }
    }

    /// Rebind when the resolved target changed (daemon restart/rotation).
    fn refresh_log_path(&mut self) {
        if let Some(target) = Self::resolve_log_target() {
            if self.log_path.as_ref() != Some(&target) {
                self.log_tailer = Some(LogTailer::new(&target));
                self.log_path = Some(target);
            }
        }
    }

    fn is_claude_process_running(&mut self) -> bool {
        self.system.refresh_processes_specifics(
            sysinfo::ProcessRefreshKind::new().with_cmd(sysinfo::UpdateKind::OnlyIfNotSet),
        );
        for proc in self.system.processes().values() {
            let name = proc.name().to_lowercase();
            if name == "claude" || name == "claude.exe" {
                return true;
            }
            // Node-spawned Claude: only count processes whose EXECUTABLE
            // is node and whose command line references the claude-code
            // package. Matching any process's free-form cmdline counted
            // editors, greps, and even Dex's own arguments.
            if name == "node" || name == "node.exe" {
                let cmdline = proc.cmd().join(" ").to_lowercase();
                if cmdline.contains("@anthropic-ai/claude-code") || cmdline.contains("claude.js") {
                    return true;
                }
            }
        }
        false
    }
}

impl Default for ClaudeCodeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentAdapter for ClaudeCodeAdapter {
    fn agent_type(&self) -> AgentType {
        AgentType::ClaudeCode
    }

    fn data_contract(&self) -> AdapterDataContract {
        let allowed_log_locations = dirs::home_dir()
            .map(|p| {
                vec![
                    p.join(".claude").join("daemon.log"),
                    p.join(".claude").join("logs"),
                ]
            })
            .unwrap_or_default();

        AdapterDataContract {
            allowed_process_sources: vec!["claude.exe".to_string(), "claude".to_string()],
            allowed_log_locations,
            polling_interval: Duration::from_secs(3),
            retained_metadata: vec![
                "state".to_string(),
                "session_id".to_string(),
                "duration_ms".to_string(),
            ],
            prohibited_data: vec![
                "full_prompt".to_string(),
                "file_diffs".to_string(),
                "source_code".to_string(),
                "clipboard".to_string(),
            ],
        }
    }

    fn detect_installation(&self) -> Result<Option<AgentInstallation>, AgentError> {
        let mut is_installed = false;
        let mut exe_path = None;

        // 1. Check npm global install on Windows
        if let Some(appdata) = dirs::data_dir() {
            let npm_claude = appdata.join("npm").join("claude.ps1");
            let npm_claude_cmd = appdata.join("npm").join("claude.cmd");
            if npm_claude.exists() {
                is_installed = true;
                exe_path = Some(npm_claude.to_string_lossy().to_string());
            } else if npm_claude_cmd.exists() {
                is_installed = true;
                exe_path = Some(npm_claude_cmd.to_string_lossy().to_string());
            }
        }

        // NOTE: ~/.claude directory existence alone does not prove an
        // install (config outlives uninstall) and must not invent an
        // executable path. Installed == a shim/executable exists.

        Ok(Some(AgentInstallation {
            agent_type: AgentType::ClaudeCode,
            is_installed,
            executable_path: exe_path,
            log_path: self.log_path.as_ref().map(|p| p.to_string_lossy().to_string()),
            version: None,
        }))
    }

    fn collect_evidence(&mut self) -> Result<Vec<Evidence>, AgentError> {
        let mut evidence = Vec::new();
        let now = Utc::now();

        // 1. Process evidence (presence only — resolver maps it to Idle).
        let is_running = self.is_claude_process_running();
        if is_running {
            evidence.push(Evidence {
                source: EvidenceSource::Process,
                observed_at: now,
                description: "Claude Code CLI active process".to_string(),
                strength: 0.40,
                expires_at: Some(now + ChronoDuration::seconds(10)),
            });
        }

        // 2. Drain the tailer even when the process is gone (exit backlog
        // belongs to the ending session); skip directory walks when idle
        // with no prior active session log.
        if is_running || self.log_tailer.is_some() {
            self.refresh_log_path();
        }
        if let Some(ref mut tailer) = self.log_tailer {
            match tailer.read_new_lines() {
                Ok(lines) => {
                    // One evidence per marker kind per poll.
                    let (mut seen_working, mut seen_waiting, mut seen_completed, mut seen_error) =
                        (false, false, false, false);
                    for line in lines {
                        let lower = line.to_lowercase();
                        if !seen_working
                            && (lower.contains("running tool") || lower.contains("executing") || lower.contains("thinking"))
                        {
                            seen_working = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Claude Code executing tool / thinking".to_string(),
                                strength: 0.80,
                                expires_at: Some(now + ChronoDuration::seconds(8)),
                            });
                        } else if !seen_waiting
                            && (lower.contains("waiting for user") || lower.contains("input required") || lower.contains("confirm"))
                        {
                            seen_waiting = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Claude Code waiting for user confirmation".to_string(),
                                strength: 0.85,
                                expires_at: Some(now + ChronoDuration::seconds(15)),
                            });
                        } else if !seen_completed
                            && (lower.contains("task completed") || lower.contains("finished") || lower.contains("done"))
                        {
                            seen_completed = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Claude Code task completed".to_string(),
                                strength: 0.90,
                                expires_at: Some(now + ChronoDuration::seconds(20)),
                            });
                        } else if !seen_error
                            && (lower.contains("error:") || lower.contains("failed to execute"))
                        {
                            seen_error = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Claude Code execution error".to_string(),
                                strength: 0.80,
                                expires_at: Some(now + ChronoDuration::seconds(15)),
                            });
                        }
                    }
                }
                Err(e) => {
                    log::warn!(target: "agents", "Claude log tail read failed: {e}");
                }
            }
        }

        Ok(evidence)
    }
}
