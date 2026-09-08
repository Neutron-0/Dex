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

    fn init_log_path(&mut self) {
        if let Some(home) = dirs::home_dir() {
            let claude_dir = home.join(".claude");
            if claude_dir.exists() {
                // Check daemon.log, history.jsonl, or logs/ directory
                let daemon_log = claude_dir.join("daemon.log");
                let history_log = claude_dir.join("history.jsonl");
                let logs_dir = claude_dir.join("logs");

                let target = if daemon_log.exists() {
                    Some(daemon_log)
                } else if history_log.exists() {
                    Some(history_log)
                } else if logs_dir.exists() {
                    std::fs::read_dir(&logs_dir).ok().and_then(|entries| {
                        let mut files: Vec<PathBuf> = entries
                            .filter_map(|e| e.ok().map(|de| de.path()))
                            .filter(|p| p.is_file())
                            .collect();
                        files.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
                        files.pop()
                    })
                } else {
                    None
                };

                if let Some(log_file) = target {
                    self.log_tailer = Some(LogTailer::new(&log_file));
                    self.log_path = Some(log_file);
                }
            }
        }
    }

    fn is_claude_process_running(&mut self) -> bool {
        self.system.refresh_processes();
        for proc in self.system.processes().values() {
            let name = proc.name().to_lowercase();
            if name == "claude" || name == "claude.exe" {
                return true;
            }
            // Check cmdline if node was spawned as claude
            let cmdline = proc.cmd().join(" ").to_lowercase();
            if cmdline.contains("@anthropic-ai/claude-code") || cmdline.contains("claude-code") || cmdline.contains("claude.js") {
                return true;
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
            .map(|p| vec![p.join(".claude").join("daemon.log"), p.join(".claude").join("history.jsonl")])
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

        // 2. Check ~/.claude configuration presence
        if !is_installed {
            if let Some(home) = dirs::home_dir() {
                let claude_dir = home.join(".claude");
                if claude_dir.exists() {
                    is_installed = true;
                    exe_path = Some("~/.claude (CLI Configuration)".to_string());
                }
            }
        }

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

        // 1. Process Evidence
        let is_running = self.is_claude_process_running();
        if is_running {
            evidence.push(Evidence {
                source: EvidenceSource::Process,
                observed_at: now,
                description: "Claude Code CLI active process".to_string(),
                strength: 0.40,
                expires_at: Some(now + ChronoDuration::seconds(10)),
            });
        } else {
            return Ok(evidence);
        }

        // 2. Refresh log path if needed
        if self.log_tailer.is_none() {
            self.init_log_path();
        }

        // 3. Log Marker Evidence
        if let Some(ref mut tailer) = self.log_tailer {
            if let Ok(lines) = tailer.read_new_lines() {
                for line in lines {
                    let lower = line.to_lowercase();
                    if lower.contains("running tool") || lower.contains("executing") || lower.contains("thinking") {
                        evidence.push(Evidence {
                            source: EvidenceSource::LogFile,
                            observed_at: now,
                            description: "Claude Code executing tool / thinking".to_string(),
                            strength: 0.80,
                            expires_at: Some(now + ChronoDuration::seconds(8)),
                        });
                    } else if lower.contains("waiting for user") || lower.contains("input required") || lower.contains("confirm") {
                        evidence.push(Evidence {
                            source: EvidenceSource::LogFile,
                            observed_at: now,
                            description: "Claude Code waiting for user confirmation".to_string(),
                            strength: 0.85,
                            expires_at: Some(now + ChronoDuration::seconds(15)),
                        });
                    } else if lower.contains("task completed") || lower.contains("finished") || lower.contains("done") {
                        evidence.push(Evidence {
                            source: EvidenceSource::LogFile,
                            observed_at: now,
                            description: "Claude Code task completed".to_string(),
                            strength: 0.90,
                            expires_at: Some(now + ChronoDuration::seconds(20)),
                        });
                    } else if lower.contains("error:") || lower.contains("failed to execute") {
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
        }

        Ok(evidence)
    }
}
