//! Tiered Autonomy & Permission Policy (Tiers 0–4)
//!
//! Note on Windows process isolation:
//! Neither a Windows Job Object, a command blocklist, nor an interactive approval
//! dialog constitutes an OS-enforced security sandbox. Tier 4 operations remain
//! strictly blocked unless a separately verified OS-isolated runtime (such as
//! Windows Sandbox or an AppContainer) is explicitly configured.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyTier {
    /// Tier 0: Read-only desktop/UI/workspace observation — autonomous.
    Tier0Observation = 0,
    /// Tier 1: Reversible UI interaction (focus, switch tab, type, click) — autonomous within task.
    Tier1ReversibleInteraction = 1,
    /// Tier 2: Authorized workspace operations (file edits, builds, tests) — autonomous with checkpoints.
    Tier2WorkspaceOperation = 2,
    /// Tier 3: Externally consequential or sensitive operations — requires explicit user approval.
    Tier3ExternallyConsequential = 3,
    /// Tier 4: Unrestricted privileged or destructive host operations — strictly blocked.
    Tier4RestrictedBlocked = 4,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyDecision {
    AllowAutonomous,
    AllowWithCheckpoint,
    RequireApproval { reason: String },
    Block { reason: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutonomyPolicy {
    /// Maximum tier allowed to run autonomously without prompting (default: Tier 2 within workspace).
    pub max_autonomous_tier: AutonomyTier,
    /// Explicit authorized workspace roots for Tier 2 file/build operations.
    pub authorized_workspaces: Vec<String>,
    /// Whether an OS-enforced sandbox is verified for Tier 4 (always false by default).
    pub verified_os_sandbox_available: bool,
}

impl Default for AutonomyPolicy {
    fn default() -> Self {
        let cwd = std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| ".".to_string());
        Self {
            max_autonomous_tier: AutonomyTier::Tier2WorkspaceOperation,
            authorized_workspaces: vec![cwd],
            verified_os_sandbox_available: false,
        }
    }
}

/// Process-wide ceiling applied to newly constructed policies.
///
/// Defaults to Tier 2 (unchanged behavior). Users can tighten it in Settings;
/// it can never be raised above Tier 2 because Tier 3/4 always require
/// approval/blocking regardless of configuration.
static ACTIVE_MAX_TIER: AtomicU8 = AtomicU8::new(AutonomyTier::Tier2WorkspaceOperation as u8);

impl AutonomyTier {
    /// Parse a persisted settings value. Unknown values fall back to the
    /// default Tier 2 rather than silently tightening or loosening policy.
    pub fn parse_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "tier0" | "tier_0" | "observation" | "observations" => Self::Tier0Observation,
            "tier1" | "tier_1" | "reversible" => Self::Tier1ReversibleInteraction,
            _ => Self::Tier2WorkspaceOperation,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Tier0Observation => "tier0",
            Self::Tier1ReversibleInteraction => "tier1",
            Self::Tier2WorkspaceOperation => "tier2",
            Self::Tier3ExternallyConsequential | Self::Tier4RestrictedBlocked => "tier2",
        }
    }
}

/// Apply a user-selected autonomy ceiling to future policy instances.
/// Values above Tier 2 are clamped: approval/blocking tiers cannot be made
/// autonomous by configuration.
pub fn set_active_max_tier(tier: AutonomyTier) {
    let clamped = match tier {
        AutonomyTier::Tier0Observation | AutonomyTier::Tier1ReversibleInteraction => tier,
        _ => AutonomyTier::Tier2WorkspaceOperation,
    };
    ACTIVE_MAX_TIER.store(clamped as u8, Ordering::SeqCst);
}

pub fn active_max_tier() -> AutonomyTier {
    match ACTIVE_MAX_TIER.load(Ordering::SeqCst) {
        0 => AutonomyTier::Tier0Observation,
        1 => AutonomyTier::Tier1ReversibleInteraction,
        _ => AutonomyTier::Tier2WorkspaceOperation,
    }
}

impl AutonomyPolicy {
    pub fn with_workspaces(workspaces: Vec<String>) -> Self {
        Self {
            authorized_workspaces: workspaces,
            ..Default::default()
        }
    }

    /// Policy honoring the process-wide user ceiling (Settings → Autonomy).
    /// Use this at dispatch points instead of `default()` so a tightened
    /// ceiling actually takes effect.
    pub fn current() -> Self {
        Self {
            max_autonomous_tier: active_max_tier(),
            ..Default::default()
        }
    }

    /// Classify a tool invocation into AutonomyTier 0..4 and return an authoritative decision.
    pub fn evaluate_tool(&self, tool_id: &str, args: &Value) -> (AutonomyTier, AutonomyDecision) {
        let tier = self.classify_tool(tool_id, args);
        let decision = match tier {
            AutonomyTier::Tier0Observation | AutonomyTier::Tier1ReversibleInteraction => {
                if tier <= self.max_autonomous_tier {
                    AutonomyDecision::AllowAutonomous
                } else {
                    AutonomyDecision::RequireApproval {
                        reason: format!("Tool '{tool_id}' exceeds max autonomous tier"),
                    }
                }
            }
            AutonomyTier::Tier2WorkspaceOperation => {
                if self.is_within_authorized_workspace(args) && tier <= self.max_autonomous_tier {
                    AutonomyDecision::AllowWithCheckpoint
                } else {
                    AutonomyDecision::RequireApproval {
                        reason: format!(
                            "Workspace operation '{tool_id}' targets a path outside authorized workspaces"
                        ),
                    }
                }
            }
            AutonomyTier::Tier3ExternallyConsequential => AutonomyDecision::RequireApproval {
                reason: format!("Tool '{tool_id}' performs an externally consequential or sensitive action"),
            },
            AutonomyTier::Tier4RestrictedBlocked => {
                if self.verified_os_sandbox_available {
                    AutonomyDecision::RequireApproval {
                        reason: format!("Tier 4 operation '{tool_id}' requires explicit approval in OS sandbox"),
                    }
                } else {
                    AutonomyDecision::Block {
                        reason: format!(
                            "Blocked Tier 4 destructive/privileged operation '{tool_id}': no verified OS sandbox available"
                        ),
                    }
                }
            }
        };

        (tier, decision)
    }

    pub fn classify_tool(&self, tool_id: &str, args: &Value) -> AutonomyTier {
        // Check for Tier 4 destructive patterns in shell/script/file arguments first
        if Self::contains_tier4_destructive_pattern(args) {
            return AutonomyTier::Tier4RestrictedBlocked;
        }

        match tool_id {
            // Tier 0: Read-only observation
            "get_system_stats"
            | "list_windows"
            | "get_active_context"
            | "take_screenshot"
            | "take_region_screenshot"
            | "show_som_numbers"
            | "find_ui_element"
            | "dump_window_accessibility_tree"
            | "vlm_visual_ground"
            | "vlm_describe_screen"
            | "browser_dom_inspect"
            | "recall"
            | "list_memories"
            | "web_search"
            | "fetch_url" => AutonomyTier::Tier0Observation,

            // Reading a file is observation only inside the authorized
            // workspace. Anywhere else (SSH keys, browser profiles, other
            // users' projects) the content is an exfiltration target for a
            // prompt-injected goal, so it needs explicit approval — the same
            // containment rule write_file already follows.
            "read_file" => {
                if self.is_within_authorized_workspace(args) {
                    AutonomyTier::Tier0Observation
                } else {
                    AutonomyTier::Tier3ExternallyConsequential
                }
            }

            // Directory enumeration is observation only inside the
            // authorized workspace as well. Otherwise a prompt-injected goal
            // could map the user's home directory, credential stores and
            // whole disk tree with no approval at all — a metadata-only
            // exfiltration channel that bypasses the read_file rule.
            "list_directory" => {
                if self.is_within_authorized_workspace_at(args, &["path"]) {
                    AutonomyTier::Tier0Observation
                } else {
                    AutonomyTier::Tier3ExternallyConsequential
                }
            }
            "search_files" => {
                if self.is_within_authorized_workspace_at(args, &["root"]) {
                    AutonomyTier::Tier0Observation
                } else {
                    AutonomyTier::Tier3ExternallyConsequential
                }
            }

            // Git metadata (branch, changed file names, commit subjects) of an
            // arbitrary repository is still information about other projects
            // on the host, so it is scoped to the workspace like the file
            // tools.
            "git_status" => {
                if self.is_within_authorized_workspace_at(args, &["repo_path"]) {
                    AutonomyTier::Tier0Observation
                } else {
                    AutonomyTier::Tier3ExternallyConsequential
                }
            }

            "wait_for_window" => AutonomyTier::Tier0Observation,
            "wait_for_screen_change" => AutonomyTier::Tier0Observation,

            // Tier 1: Reversible desktop/browser/memory interaction
            "focus_window"
            | "snap_window"
            | "scroll_mouse"
            | "remember"
            | "voice_text_edit" => AutonomyTier::Tier1ReversibleInteraction,

            // Tab close can destroy unsaved form state -> Tier3; other tab
            // actions (list/switch/new) stay Tier1. SOM clicks are physical
            // clicks: same tier as computer left_click targets.
            "browser_tabs" => {
                let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
                if action == "close" {
                    AutonomyTier::Tier3ExternallyConsequential
                } else {
                    AutonomyTier::Tier1ReversibleInteraction
                }
            }
            "click_som_number" => AutonomyTier::Tier1ReversibleInteraction,

            // Launching by friendly alias is Tier1; launching an explicit
            // path/protocol handler, or a bare shell/interpreter name
            // (powershell/cmd/regedit/...), is arbitrary code execution -> Tier3.
            "launch_app" => {
                let name = ["app_name", "app", "name", "application"]
                    .iter()
                    .find_map(|k| args.get(*k).and_then(|v| v.as_str()))
                    .unwrap_or("");
                let bare = name
                    .trim()
                    .to_ascii_lowercase()
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or("")
                    .to_string();
                let bare = bare.strip_suffix(".exe").unwrap_or(&bare).to_string();
                const DANGEROUS_APPS: &[&str] = &[
                    "powershell", "pwsh", "cmd", "wt", "regedit", "rundll32", "mshta",
                    "wscript", "cscript", "forfiles", "certutil", "bitsadmin", "bash", "sh",
                    "python", "pythonw", "node", "schtasks", "netsh", "reg", "taskkill",
                    "format", "diskpart",
                ];
                if name.contains('\\') || name.contains('/') || name.contains(':') || DANGEROUS_APPS.contains(&bare.as_str()) {
                    AutonomyTier::Tier3ExternallyConsequential
                } else {
                    AutonomyTier::Tier1ReversibleInteraction
                }
            }

            "browser_actuate" => {
                let action_type = args
                    .get("action_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if action_type == "evaluate" {
                    AutonomyTier::Tier3ExternallyConsequential
                } else {
                    AutonomyTier::Tier1ReversibleInteraction
                }
            }

            "computer" => {
                let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
                if action == "screenshot" || action == "wait" {
                    AutonomyTier::Tier0Observation
                } else {
                    AutonomyTier::Tier1ReversibleInteraction
                }
            }

            "computer_use" => {
                let primitive = args.get("primitive").and_then(|v| v.as_str()).unwrap_or("");
                match primitive {
                    "read_ui_state" | "capture_screenshot" | "inspect_browser" | "wait_for_state"
                    | "detect_dialog_or_error" => AutonomyTier::Tier0Observation,
                    "close_app" => AutonomyTier::Tier3ExternallyConsequential,
                    // Parity with the standalone tools: the same physical
                    // action must not get a weaker tier just because it
                    // arrives via the computer_use alias. Standalone
                    // send_hotkey/type_text are Tier3; hotkey/typing chains
                    // (Win+R -> powershell -> Enter) are the canonical
                    // prompt-injection execution path.
                    "send_hotkey" | "key_press_release" | "type_text" | "paste_text" => {
                        AutonomyTier::Tier3ExternallyConsequential
                    }
                    // Arbitrary process launch: bare shell/interpreter names
                    // are code execution, not "friendly aliases".
                    "open_app" => {
                        let name = args
                            .get("app_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_ascii_lowercase();
                        let bare = name.rsplit(['\\', '/']).next().unwrap_or(&name);
                        let bare = bare.strip_suffix(".exe").unwrap_or(bare);
                        const DANGEROUS_APPS: &[&str] = &[
                            "powershell", "pwsh", "cmd", "wt", "regedit", "rundll32",
                            "mshta", "wscript", "cscript", "forfiles", "certutil",
                            "bitsadmin", "bash", "sh", "python", "pythonw", "node",
                            "schtasks", "netsh", "reg", "taskkill", "format", "diskpart",
                        ];
                        if name.contains('\\')
                            || name.contains('/')
                            || name.contains(':')
                            || DANGEROUS_APPS.contains(&bare)
                        {
                            AutonomyTier::Tier3ExternallyConsequential
                        } else {
                            AutonomyTier::Tier1ReversibleInteraction
                        }
                    }
                    // Clicks/drags aimed at destructive controls are
                    // externally consequential regardless of the alias used.
                    "click_element" | "double_click" | "right_click" => {
                        let target = args
                            .get("target")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        const DESTRUCTIVE: &[&str] = &[
                            "delete", "remove", "uninstall", "format", "erase", "wipe",
                            "pay now", "checkout", "purchase", "destroy", "deactivate account",
                            "close account", "shut down", "restart computer",
                        ];
                        if DESTRUCTIVE.iter().any(|d| target.contains(d)) {
                            AutonomyTier::Tier3ExternallyConsequential
                        } else {
                            AutonomyTier::Tier1ReversibleInteraction
                        }
                    }
                    _ => AutonomyTier::Tier1ReversibleInteraction,
                }
            }

            // Tier 2: Authorized workspace file/build operations
            "write_file" | "code_edit" | "apply_patch" => AutonomyTier::Tier2WorkspaceOperation,

            // Tier 3: Externally consequential or arbitrary host shell/skill execution
            "execute_terminal_command"
            | "terminal_create_session"
            | "terminal_send_input"
            | "execute_skill"
            | "self_engineer_skill"
            | "control_hardware_setting"
            | "send_hotkey"
            | "type_text"
            | "ui_automation_actuator"
            | "multi_app_orchestrator"
            | "coding_agent"
            | "deep_research" => AutonomyTier::Tier3ExternallyConsequential,

            _ => AutonomyTier::Tier3ExternallyConsequential,
        }
    }

    /// Strict containment check: the tool must name a path explicitly.
    /// A missing path is never "inside the workspace".
    fn is_within_authorized_workspace(&self, args: &Value) -> bool {
        let Some(path_str) = args.get("path").and_then(|v| v.as_str()) else {
            return false;
        };
        self.path_is_within_workspace(path_str)
    }

    /// Workspace containment for a tool whose path argument may live under
    /// any of `keys`. A missing argument means "the current directory"
    /// (the same default the file tools use), which is the authorized
    /// workspace in the default policy.
    fn is_within_authorized_workspace_at(&self, args: &Value, keys: &[&str]) -> bool {
        let path_str = keys
            .iter()
            .find_map(|k| args.get(*k).and_then(|v| v.as_str()))
            .unwrap_or(".");
        self.path_is_within_workspace(path_str)
    }

    /// True when `path_str` resolves inside one of the authorized
    /// workspace roots.
    fn path_is_within_workspace(&self, path_str: &str) -> bool {
        let target = std::path::Path::new(path_str);
        let abs_target = if target.is_absolute() {
            target.to_path_buf()
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(target)
        } else {
            return false;
        };

        // Component-wise containment: a raw string-prefix check would let
        // workspace "D:\Vault\Dex" authorize sibling "D:\Vault\Dex-backup".
        let norm_target = Self::normalize_for_containment(&abs_target);
        self.authorized_workspaces.iter().any(|ws| {
            let norm_ws = Self::normalize_for_containment(std::path::Path::new(ws));
            norm_target.starts_with(&norm_ws)
        })
    }

    /// Best-effort absolute normalization for containment checks: resolve
    /// symlinks/canonical form when the path exists (or its parent does),
    /// otherwise resolve `.`/`..` lexically. Result is compared with
    /// `Path::starts_with` (component-wise, separator-safe).
    fn normalize_for_containment(path: &std::path::Path) -> std::path::PathBuf {
        use std::path::Component;
        if let Ok(canon) = std::fs::canonicalize(path) {
            return canon;
        }
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
            if let Ok(canon_parent) = std::fs::canonicalize(parent) {
                return canon_parent.join(name);
            }
        }
        let mut out = std::path::PathBuf::new();
        for comp in path.components() {
            match comp {
                Component::CurDir => {}
                Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other.as_os_str()),
            }
        }
        out
    }

    fn contains_tier4_destructive_pattern(args: &Value) -> bool {
        let serialized = args.to_string().to_ascii_lowercase();
        const BLOCKED_PATTERNS: &[&str] = &[
            "format-volume",
            "format-partition",
            "remove-item -recurse c:\\",
            "rm -rf /",
            "del /s /q c:\\",
            "bcdedit",
            "diskpart",
            "cipher /w:c:",
            "reg delete hklm\\",
        ];
        BLOCKED_PATTERNS.iter().any(|p| serialized.contains(p))
    }
}

#[cfg(test)]
mod settings_ceiling_tests {
    use super::*;

    #[test]
    fn directory_and_git_enumeration_need_approval_outside_workspace() {
        let workspace = std::env::temp_dir();
        let policy = AutonomyPolicy::with_workspaces(vec![workspace.to_string_lossy().to_string()]);

        // Inside the workspace: autonomous observation.
        let inside = workspace.join("subdir");
        let (tier, decision) = policy.evaluate_tool(
            "list_directory",
            &serde_json::json!({ "path": inside.to_string_lossy() }),
        );
        assert_eq!(tier, AutonomyTier::Tier0Observation);
        assert!(matches!(decision, AutonomyDecision::AllowAutonomous));

        // A missing path means "current directory". That is the authorized
        // workspace in the *default* policy...
        let default_policy = AutonomyPolicy::default();
        let (tier, decision) =
            default_policy.evaluate_tool("list_directory", &serde_json::json!({}));
        assert_eq!(tier, AutonomyTier::Tier0Observation);
        assert!(matches!(decision, AutonomyDecision::AllowAutonomous));

        // ...but not when the policy authorizes a different workspace: the
        // process cwd is then outside every authorized root and listing it
        // must ask for approval.
        let (tier, decision) = policy.evaluate_tool("list_directory", &serde_json::json!({}));
        assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);
        assert!(matches!(decision, AutonomyDecision::RequireApproval { .. }));

        // Outside the workspace: metadata about other projects on the host
        // must not be harvested without approval.
        let outside = if cfg!(windows) {
            "C:\\Windows"
        } else {
            "/etc"
        };
        let (tier, decision) =
            policy.evaluate_tool("list_directory", &serde_json::json!({ "path": outside }));
        assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);
        assert!(
            matches!(decision, AutonomyDecision::RequireApproval { .. }),
            "out-of-workspace listing must park for approval, got {decision:?}"
        );

        // search_files uses the "root" argument.
        let (tier, decision) = policy.evaluate_tool(
            "search_files",
            &serde_json::json!({ "root": outside, "pattern": "secret" }),
        );
        assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);
        assert!(matches!(decision, AutonomyDecision::RequireApproval { .. }));

        // git_status uses "repo_path".
        let (tier, decision) = policy.evaluate_tool(
            "git_status",
            &serde_json::json!({ "repo_path": outside }),
        );
        assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);
        assert!(matches!(decision, AutonomyDecision::RequireApproval { .. }));
    }

    #[test]
    fn settings_values_parse_and_clamp_to_tier2() {
        assert_eq!(AutonomyTier::parse_setting("tier0"), AutonomyTier::Tier0Observation);
        assert_eq!(
            AutonomyTier::parse_setting("TIER1"),
            AutonomyTier::Tier1ReversibleInteraction
        );
        assert_eq!(
            AutonomyTier::parse_setting("tier2"),
            AutonomyTier::Tier2WorkspaceOperation
        );
        // Unknown/legacy values fall back to the default Tier 2.
        assert_eq!(
            AutonomyTier::parse_setting("tier9"),
            AutonomyTier::Tier2WorkspaceOperation
        );
        assert_eq!(
            AutonomyTier::parse_setting(""),
            AutonomyTier::Tier2WorkspaceOperation
        );
        // Tier 3/4 can never be made autonomous by configuration.
        assert_eq!(AutonomyTier::Tier3ExternallyConsequential.as_setting(), "tier2");
        assert_eq!(AutonomyTier::Tier4RestrictedBlocked.as_setting(), "tier2");
    }

    #[test]
    fn read_file_needs_approval_outside_authorized_workspace() {
        let workspace = std::env::temp_dir();
        let policy = AutonomyPolicy::with_workspaces(vec![workspace.to_string_lossy().to_string()]);

        let inside = workspace.join("notes.txt");
        let (tier, decision) = policy.evaluate_tool(
            "read_file",
            &serde_json::json!({ "path": inside.to_string_lossy() }),
        );
        assert_eq!(tier, AutonomyTier::Tier0Observation);
        assert!(matches!(decision, AutonomyDecision::AllowAutonomous));

        // Absolute path far outside the workspace (credential-like target).
        let outside = if cfg!(windows) {
            "C:\\Windows\\win.ini"
        } else {
            "/etc/hostname"
        };
        let (tier, decision) =
            policy.evaluate_tool("read_file", &serde_json::json!({ "path": outside }));
        assert_eq!(tier, AutonomyTier::Tier3ExternallyConsequential);
        assert!(
            matches!(decision, AutonomyDecision::RequireApproval { .. }),
            "outside-workspace reads must park for approval, got {decision:?}"
        );
    }

    #[test]
    fn current_policy_honors_tightened_ceiling_then_restores() {
        // Single test owns the global to avoid cross-test races.
        set_active_max_tier(AutonomyTier::Tier1ReversibleInteraction);
        assert_eq!(active_max_tier(), AutonomyTier::Tier1ReversibleInteraction);

        let policy = AutonomyPolicy::current();
        let args = serde_json::json!({ "path": "notes.txt", "content": "x" });
        let (tier, decision) = policy.evaluate_tool("write_file", &args);
        assert_eq!(tier, AutonomyTier::Tier2WorkspaceOperation);
        assert!(
            matches!(decision, AutonomyDecision::RequireApproval { .. }),
            "a Tier 2 write must require approval under a Tier 1 ceiling, got {decision:?}"
        );

        // Observations stay autonomous under the tightest ceiling.
        let (_, decision) = policy.evaluate_tool("list_windows", &serde_json::json!({}));
        assert!(matches!(decision, AutonomyDecision::AllowAutonomous));

        // Attempting to raise past Tier 2 clamps back to Tier 2 (no bypass).
        set_active_max_tier(AutonomyTier::Tier4RestrictedBlocked);
        assert_eq!(active_max_tier(), AutonomyTier::Tier2WorkspaceOperation);
        let (_, decision) = AutonomyPolicy::current()
            .evaluate_tool("write_file", &serde_json::json!({ "path": "notes.txt", "content": "x" }));
        assert!(matches!(decision, AutonomyDecision::AllowWithCheckpoint));

        // Restore the process default for other tests / later dispatches.
        set_active_max_tier(AutonomyTier::Tier2WorkspaceOperation);
        assert_eq!(active_max_tier(), AutonomyTier::Tier2WorkspaceOperation);
    }
}

