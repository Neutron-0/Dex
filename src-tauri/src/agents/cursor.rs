//! Cursor External Agent Adapter
//!
//! Gathers evidence from local Cursor IDE installations on Windows (process presence,
//! incremental log markers) obeying the strict minimal Data Contract.

use super::adapter::{AgentAdapter, AgentError};
use super::tailer::LogTailer;
use super::types::{AdapterDataContract, AgentInstallation, AgentType, Evidence, EvidenceSource};
use chrono::{Duration as ChronoDuration, Utc};
use std::path::PathBuf;
use std::time::Duration;
use sysinfo::System;

pub struct CursorAdapter {
    system: System,
    log_tailer: Option<LogTailer>,
    log_path: Option<PathBuf>,
}

impl CursorAdapter {
    pub fn new() -> Self {
        let mut adapter = Self {
            system: System::new(),
            log_tailer: None,
            log_path: None,
        };
        adapter.init_log_path();
        adapter
    }

    /// Resolve the current Cursor log target (pure; no state change).
    fn resolve_log_target() -> Option<PathBuf> {
        // Look for Cursor log directory in standard Windows user paths
        let appdata = dirs::data_dir()?;
        let cursor_logs = appdata.join("Cursor").join("logs");
        if !cursor_logs.exists() {
            return None;
        }
        let entries = std::fs::read_dir(&cursor_logs).ok()?;
        let mut session_dirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|de| de.path()))
            .filter(|p| p.is_dir())
            .collect();
        session_dirs.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());

        let latest_dir = session_dirs.last()?;
        let candidate_main = latest_dir.join("main.log");
        let candidate_renderer = latest_dir.join("window1").join("renderer.log");
        if candidate_main.exists() {
            return Some(candidate_main);
        }
        if candidate_renderer.exists() {
            return Some(candidate_renderer);
        }
        // Fallback: newest .log file in the session dir (mtime-descending,
        // not arbitrary read_dir order).
        let files = std::fs::read_dir(latest_dir).ok()?;
        let mut logs: Vec<PathBuf> = files
            .filter_map(|f| f.ok().map(|de| de.path()))
            .filter(|p| p.extension().is_some_and(|ext| ext == "log"))
            .collect();
        logs.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
        logs.pop()
    }

    fn init_log_path(&mut self) {
        if let Some(log_file) = Self::resolve_log_target() {
            self.log_tailer = Some(LogTailer::new(&log_file));
            self.log_path = Some(log_file);
        }
    }

    /// Rebind the tailer when the resolved log target changed (new Cursor
    /// session directory). Called every poll: the old code resolved once
    /// at startup and tailed a dead file forever after rotation.
    fn refresh_log_path(&mut self) {
        if let Some(target) = Self::resolve_log_target() {
            if self.log_path.as_ref() != Some(&target) {
                self.log_tailer = Some(LogTailer::new(&target));
                self.log_path = Some(target);
            }
        }
    }

    fn is_cursor_process_running(&mut self) -> bool {
        self.system
            .refresh_processes_specifics(sysinfo::ProcessRefreshKind::new());
        for proc in self.system.processes().values() {
            let name = proc.name().to_lowercase();
            if name == "cursor.exe" || name == "cursor" {
                return true;
            }
        }
        false
    }
}

impl Default for CursorAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentAdapter for CursorAdapter {
    fn agent_type(&self) -> AgentType {
        AgentType::Cursor
    }

    fn data_contract(&self) -> AdapterDataContract {
        let allowed_log_locations = dirs::data_dir()
            .map(|p| vec![p.join("Cursor").join("logs")])
            .unwrap_or_default();

        AdapterDataContract {
            allowed_process_sources: vec!["cursor.exe".to_string(), "cursor".to_string()],
            allowed_log_locations,
            polling_interval: Duration::from_secs(3),
            retained_metadata: vec![
                "state".to_string(),
                "session_id".to_string(),
                "error_kind".to_string(),
            ],
            prohibited_data: vec![
                "full_prompt".to_string(),
                "file_diffs".to_string(),
                "source_code".to_string(),
                "clipboard".to_string(),
                "screenshot".to_string(),
            ],
        }
    }

    fn detect_installation(&self) -> Result<Option<AgentInstallation>, AgentError> {
        let mut exe_path = None;
        let mut is_installed = false;

        if let Some(local_appdata) = dirs::data_local_dir() {
            let cursor_exe = local_appdata.join("Programs").join("cursor").join("Cursor.exe");
            if cursor_exe.exists() {
                is_installed = true;
                exe_path = Some(cursor_exe.to_string_lossy().to_string());
            }
        }

        if !is_installed {
            let prog_files = PathBuf::from("C:\\Program Files\\Cursor\\Cursor.exe");
            if prog_files.exists() {
                is_installed = true;
                exe_path = Some(prog_files.to_string_lossy().to_string());
            }
        }

        // NOTE: an AppData\Cursor directory alone does NOT prove an
        // install (stale profiles outlive uninstalls) and must not invent
        // an executable path string. Installed == executable exists.

        Ok(Some(AgentInstallation {
            agent_type: AgentType::Cursor,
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
        let is_running = self.is_cursor_process_running();
        if is_running {
            evidence.push(Evidence {
                source: EvidenceSource::Process,
                observed_at: now,
                description: "Cursor process actively running".to_string(),
                strength: 0.35,
                expires_at: Some(now + ChronoDuration::seconds(10)),
            });
        }

        // 2. Drain the log tailer even when the process is gone, so the
        // exit backlog (final completed/error markers) is not attributed
        // to the next session. Skip directory scans when idle with no
        // prior active session log.
        if is_running || self.log_tailer.is_some() {
            self.refresh_log_path();
        }
        if let Some(ref mut tailer) = self.log_tailer {
            match tailer.read_new_lines() {
                Ok(lines) => {
                    // One evidence per marker kind per poll (first wins):
                    // a 64 KB chunk of repeated lines must not flood the
                    // resolver with dozens of identical stamps.
                    let (mut seen_working, mut seen_waiting, mut seen_completed, mut seen_error) =
                        (false, false, false, false);
                    for line in lines {
                        let lower = line.to_lowercase();
                        if !seen_working
                            && (lower.contains("generating") || lower.contains("tool_call") || lower.contains("agent_working"))
                        {
                            seen_working = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Cursor active generation / tool execution".to_string(),
                                strength: 0.75,
                                expires_at: Some(now + ChronoDuration::seconds(8)),
                            });
                        } else if !seen_waiting
                            && (lower.contains("waiting_for_user") || lower.contains("prompt_user") || lower.contains("permission_request"))
                        {
                            seen_waiting = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Cursor waiting for user response".to_string(),
                                strength: 0.85,
                                expires_at: Some(now + ChronoDuration::seconds(15)),
                            });
                        } else if !seen_completed
                            && (lower.contains("task_completed") || lower.contains("agent_done") || lower.contains("finished generation"))
                        {
                            seen_completed = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Cursor completed task generation".to_string(),
                                strength: 0.90,
                                expires_at: Some(now + ChronoDuration::seconds(20)),
                            });
                        } else if !seen_error
                            && lower.contains("error")
                            && (lower.contains("agent") || lower.contains("execution"))
                        {
                            seen_error = true;
                            evidence.push(Evidence {
                                source: EvidenceSource::LogFile,
                                observed_at: now,
                                description: "Cursor reported agent execution error".to_string(),
                                strength: 0.80,
                                expires_at: Some(now + ChronoDuration::seconds(15)),
                            });
                        }
                    }
                }
                Err(e) => {
                    log::warn!(target: "agents", "Cursor log tail read failed: {e}");
                }
            }
        }

        Ok(evidence)
    }
}
