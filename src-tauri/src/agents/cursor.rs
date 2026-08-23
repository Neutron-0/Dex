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

    fn init_log_path(&mut self) {
        // Look for Cursor log directory in standard Windows user paths
        if let Some(appdata) = dirs::data_dir() {
            let cursor_logs = appdata.join("Cursor").join("logs");
            if cursor_logs.exists() {
                if let Ok(entries) = std::fs::read_dir(&cursor_logs) {
                    let mut session_dirs: Vec<PathBuf> = entries
                        .filter_map(|e| e.ok().map(|de| de.path()))
                        .filter(|p| p.is_dir())
                        .collect();
                    session_dirs.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());

                    if let Some(latest_dir) = session_dirs.last() {
                        let candidate_main = latest_dir.join("main.log");
                        let candidate_renderer = latest_dir.join("window1").join("renderer.log");

                        let target = if candidate_main.exists() {
                            Some(candidate_main)
                        } else if candidate_renderer.exists() {
                            Some(candidate_renderer)
                        } else {
                            // Find any .log file in the directory
                            std::fs::read_dir(latest_dir).ok().and_then(|files| {
                                files
                                    .filter_map(|f| f.ok().map(|de| de.path()))
                                    .find(|p| p.extension().map_or(false, |ext| ext == "log"))
                            })
                        };

                        if let Some(log_file) = target {
                            self.log_tailer = Some(LogTailer::new(&log_file));
                            self.log_path = Some(log_file);
                        }
                    }
                }
            }
        }
    }

    fn is_cursor_process_running(&mut self) -> bool {
        self.system.refresh_processes();
        for (_pid, proc) in self.system.processes() {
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

        // If Cursor AppData exists, it was installed on this machine
        if !is_installed {
            if let Some(appdata) = dirs::data_dir() {
                if appdata.join("Cursor").exists() {
                    is_installed = true;
                    exe_path = Some("Cursor (User Profile)".to_string());
                }
            }
        }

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

        // 1. Process Evidence
        let is_running = self.is_cursor_process_running();
        if is_running {
            evidence.push(Evidence {
                source: EvidenceSource::Process,
                observed_at: now,
                description: "Cursor process actively running".to_string(),
                strength: 0.35,
                expires_at: Some(now + ChronoDuration::seconds(10)),
            });
        } else {
            return Ok(evidence);
        }

        // 2. Refresh log path if not yet discovered
        if self.log_tailer.is_none() {
            self.init_log_path();
        }

        // 3. Log Marker Evidence
        if let Some(ref mut tailer) = self.log_tailer {
            if let Ok(lines) = tailer.read_new_lines() {
                for line in lines {
                    let lower = line.to_lowercase();
                    if lower.contains("generating") || lower.contains("tool_call") || lower.contains("agent_working") {
                        evidence.push(Evidence {
                            source: EvidenceSource::LogFile,
                            observed_at: now,
                            description: "Cursor active generation / tool execution".to_string(),
                            strength: 0.75,
                            expires_at: Some(now + ChronoDuration::seconds(8)),
                        });
                    } else if lower.contains("waiting_for_user") || lower.contains("prompt_user") || lower.contains("permission_request") {
                        evidence.push(Evidence {
                            source: EvidenceSource::LogFile,
                            observed_at: now,
                            description: "Cursor waiting for user response".to_string(),
                            strength: 0.85,
                            expires_at: Some(now + ChronoDuration::seconds(15)),
                        });
                    } else if lower.contains("task_completed") || lower.contains("agent_done") || lower.contains("finished generation") {
                        evidence.push(Evidence {
                            source: EvidenceSource::LogFile,
                            observed_at: now,
                            description: "Cursor completed task generation".to_string(),
                            strength: 0.90,
                            expires_at: Some(now + ChronoDuration::seconds(20)),
                        });
                    } else if lower.contains("error") && (lower.contains("agent") || lower.contains("execution")) {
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
        }

        Ok(evidence)
    }
}
