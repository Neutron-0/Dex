//! Win32 Context Collector with Strict PrivacyGate Enforcement
//!
//! Gathers contextual signals (foreground application, active window title,
//! workspace root) using native Win32 APIs strictly filtered through PrivacyGate.

use super::types::{AppInfo, ContextSnapshot, WorkspaceInfo};
use crate::privacy::{ContextRequest, PrivacyGate, PurposeTag, SignalType};
use chrono::Utc;
use std::path::Path;

#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};

pub struct Win32ContextCollector;

impl Win32ContextCollector {
    /// Collect current desktop context filtered by PrivacyGate permissions
    pub fn collect(purpose: PurposeTag, privacy_gate: &PrivacyGate) -> ContextSnapshot {
        let mut snapshot = ContextSnapshot::empty();
        snapshot.captured_at_utc = Utc::now().to_rfc3339();
        snapshot.ttl_seconds = 5; // 5-second freshness TTL

        // 1. Check & Collect Foreground App and Window Title
        let allow_window = privacy_gate
            .check_access(&ContextRequest::new(SignalType::ForegroundApp, purpose))
            .is_ok();

        if allow_window {
            #[cfg(target_os = "windows")]
            unsafe {
                let hwnd = GetForegroundWindow();
                if hwnd != HWND(std::ptr::null_mut()) {
                    let mut pid: u32 = 0;
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));

                    let mut title_buf = [0u16; 512];
                    let len = GetWindowTextW(hwnd, &mut title_buf);
                    let title = if len > 0 {
                        String::from_utf16_lossy(&title_buf[..len as usize])
                    } else {
                        "Unknown Window".to_string()
                    };

                    let process_name = Self::get_process_name(pid);

                    let app_info = AppInfo {
                        process_name: process_name.clone(),
                        executable_path: None,
                        process_id: pid,
                        window_class: None,
                        window_title: Some(title.clone()),
                    };

                    snapshot.foreground_app = Some(app_info);
                    snapshot.window_title = Some(title);
                }
            }

            #[cfg(not(target_os = "windows"))]
            {
                snapshot.foreground_app = Some(AppInfo {
                    process_name: "MockApp".to_string(),
                    executable_path: None,
                    process_id: 1234,
                    window_class: None,
                    window_title: Some("Mock Window Title".to_string()),
                });
                snapshot.window_title = Some("Mock Window Title".to_string());
            }
        }

        // 2. Check & Collect Workspace Info
        let allow_workspace = privacy_gate
            .check_access(&ContextRequest::new(SignalType::WorkspaceInspection, purpose))
            .is_ok();

        if allow_workspace {
            snapshot.workspace = Self::discover_workspace();
        }

        snapshot
    }

    #[cfg(target_os = "windows")]
    fn get_process_name(pid: u32) -> String {
        use sysinfo::{Pid, System};
        let mut sys = System::new();
        sys.refresh_processes();
        if let Some(proc) = sys.process(Pid::from(pid as usize)) {
            proc.name().to_string()
        } else {
            // Unknown process: say so instead of fabricating explorer.exe
            // (which also misapplied explorer's casing rules everywhere).
            "unknown".to_string()
        }
    }

    /// Discover current workspace root by traversing upwards for .git or Cargo.toml
    fn discover_workspace() -> Option<WorkspaceInfo> {
        let current_dir = std::env::current_dir().ok()?;
        let mut dir: &Path = &current_dir;

        while let Some(parent) = dir.parent() {
            if dir.join(".git").exists() || dir.join("Cargo.toml").exists() || dir.join("package.json").exists() {
                let project_name = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "workspace".to_string());

                let is_git = dir.join(".git").exists();
                let branch = if is_git {
                    Self::get_git_branch(dir)
                } else {
                    None
                };

                return Some(WorkspaceInfo {
                    root_path: dir.to_string_lossy().to_string(),
                    project_name,
                    git_branch: branch,
                    is_git_repo: is_git,
                });
            }
            dir = parent;
        }

        None
    }

    fn get_git_branch(repo_dir: &Path) -> Option<String> {
        let head_file = repo_dir.join(".git").join("HEAD");
        // Cap the read: HEAD is a one-liner in any sane repo.
        if std::fs::metadata(&head_file).ok()?.len() > 4096 {
            return None;
        }
        let content = std::fs::read_to_string(head_file).ok()?;
        let trimmed = content.trim();
        if let Some(branch_ref) = trimmed.strip_prefix("ref: refs/heads/") {
            return Some(branch_ref.to_string());
        }
        None
    }
}
