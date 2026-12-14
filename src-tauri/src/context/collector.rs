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
    /// Collect current desktop context filtered by PrivacyGate permissions.
    ///
    /// Semantics note: `workspace` is Dex's own launch-directory ancestry
    /// (the authorized workspace the autonomy policy scopes file tools
    /// to), NOT the foreground app's project — Win32 provides no reliable
    /// per-window cwd without PEB walks, so the snapshot does not pretend
    /// otherwise.
    pub fn collect(purpose: PurposeTag, privacy_gate: &PrivacyGate) -> ContextSnapshot {
        let mut snapshot = ContextSnapshot::empty();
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
                    // Clamp defensively: never trust the API length beyond
                    // the buffer (a panic here aborts the release build).
                    let len = len.clamp(0, title_buf.len() as i32);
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

        // Stamp AFTER collection: a snapshot taken before slow Win32 calls
        // could be born already-stale yet cached as fresh for its TTL.
        snapshot.captured_at_utc = Utc::now().to_rfc3339();
        snapshot
    }

    #[cfg(target_os = "windows")]
    fn get_process_name(pid: u32) -> String {
        // Direct per-pid query instead of a full System::refresh_processes
        // scan on every collect (and no snapshot pid-reuse window).
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return "unknown".to_string();
            };
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let res = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_FORMAT(0),
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(handle);
            if res.is_ok() && len > 0 {
                let full = String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]);
                return std::path::Path::new(&full)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "unknown".to_string());
            }
        }
        // Unknown process: say so instead of fabricating explorer.exe
        // (which also misapplied explorer's casing rules everywhere).
        "unknown".to_string()
    }

    /// Discover current workspace root by traversing upwards for .git or Cargo.toml
    fn discover_workspace() -> Option<WorkspaceInfo> {
        let current_dir = std::env::current_dir().ok()?;
        let mut dir: &Path = &current_dir;

        // Check-then-parent loop so the filesystem root itself is checked.
        loop {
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
            dir = dir.parent()?;
        }
    }

    /// Resolve the real git dir for a worktree/submodule (`.git` file with
    /// `gitdir: <path>`) or a normal repo (`.git` directory).
    fn resolve_git_dir(repo_dir: &Path) -> Option<std::path::PathBuf> {
        use std::io::Read;
        let dot_git = repo_dir.join(".git");
        if dot_git.is_dir() {
            return Some(dot_git);
        }
        if dot_git.is_file() {
            let mut content = String::new();
            std::fs::File::open(&dot_git)
                .ok()?
                .take(4096)
                .read_to_string(&mut content)
                .ok()?;
            let target = content.trim().strip_prefix("gitdir:")?.trim();
            let p = Path::new(target);
            return Some(if p.is_absolute() {
                p.to_path_buf()
            } else {
                repo_dir.join(p)
            });
        }
        None
    }

    fn get_git_branch(repo_dir: &Path) -> Option<String> {
        use std::io::Read;
        let head_file = Self::resolve_git_dir(repo_dir)?.join("HEAD");
        // Bounded read (take): HEAD is a one-liner in any sane repo; the
        // metadata-then-read race could otherwise load an unbounded file.
        let mut content = String::new();
        std::fs::File::open(&head_file)
            .ok()?
            .take(4096)
            .read_to_string(&mut content)
            .ok()?;
        let trimmed = content.trim();
        if let Some(branch_ref) = trimmed.strip_prefix("ref: refs/heads/") {
            return Some(branch_ref.to_string());
        }
        // Detached HEAD: report the short SHA instead of None (which was
        // indistinguishable from "not a repo").
        if trimmed.len() >= 7 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(trimmed[..7].to_string());
        }
        None
    }
}
