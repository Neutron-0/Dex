//! ChatGPT & AntiGravity Collaboration Architecture
//!
//! Provides modular, privacy-gated adapters for:
//! 1. `ReasoningAdapter` (`OpenAiCompatibleReasoningAdapter`) — collaborative idea/design refinement
//! 2. `DevelopmentAgentAdapter` (`AntiGravityHandoffAdapter`) — structured engineering handoffs
//!    with independent `git diff` and test-execution verification.

use crate::computer_use::AutonomyTier;
use crate::engine::llm::LlmClient;
use crate::privacy::PrivacyGate;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Current branch name from `.git/HEAD` (worktree-aware), or "unknown".
/// Reads at most 4 KiB; detached HEAD falls back to "unknown" (the old
/// subprocess call returned the short SHA there, which no consumer here
/// depends on).
fn current_branch_from_head(repo_path: &Path) -> String {
    fn read_head_capped(path: &Path) -> Option<String> {
        let metadata = std::fs::metadata(path).ok()?;
        if metadata.len() > 4096 {
            return None;
        }
        std::fs::read_to_string(path).ok()
    }
    fn parse_head(content: &str) -> Option<String> {
        content
            .trim()
            .strip_prefix("ref: refs/heads/")
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
    }

    let git_path = repo_path.join(".git");
    // Worktree: `.git` is a file containing `gitdir: <path>`.
    if git_path.is_file() {
        if let Some(content) = read_head_capped(&git_path) {
            if let Some(dir) = content.trim().strip_prefix("gitdir:") {
                let git_dir = PathBuf::from(dir.trim());
                if let Some(head) = read_head_capped(&git_dir.join("HEAD")) {
                    if let Some(branch) = parse_head(&head) {
                        return branch;
                    }
                }
            }
        }
        return "unknown".to_string();
    }
    match read_head_capped(&git_path.join("HEAD")).and_then(|c| parse_head(&c)) {
        Some(branch) => branch,
        None => "unknown".to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineeringHandoff {
    pub handoff_id: String,
    pub project_identity: String,
    pub repository_location: String,
    pub current_branch: String,
    pub objective: String,
    pub relevant_architecture: String,
    pub relevant_files: Vec<String>,
    pub constraints: Vec<String>,
    pub existing_issues: Vec<String>,
    pub expected_changes: Vec<String>,
    pub testing_requirements: Vec<String>,
    pub acceptance_criteria: Vec<String>,
    pub risk_level: AutonomyTier,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningProposal {
    pub summary: String,
    pub recommended_approach: String,
    pub preserved_constraints: Vec<String>,
    pub raw_response: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffDispatchResult {
    pub handoff_id: String,
    pub mode: String, // "cli" | "structured_file_handoff"
    pub artifact_path: PathBuf,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandoffVerificationResult {
    pub verified: bool,
    pub git_changed_files: Vec<String>,
    pub test_exit_code: Option<i32>,
    pub test_output_summary: String,
}

#[async_trait]
pub trait ReasoningAdapter: Send + Sync {
    async fn refine_idea(
        &self,
        topic: &str,
        project_context: &str,
        constraints: &[String],
    ) -> Result<ReasoningProposal, String>;
}

#[async_trait]
pub trait DevelopmentAgentAdapter: Send + Sync {
    fn is_cli_available(&self) -> bool;
    async fn dispatch_handoff(&self, handoff: &EngineeringHandoff) -> Result<HandoffDispatchResult, String>;
    async fn verify_handoff_outcome(
        &self,
        repo_path: &Path,
        verify_cmd: Option<&str>,
    ) -> Result<HandoffVerificationResult, String>;
}

/// OpenAI-compatible collaborative reasoning adapter (uses configured `LlmClient` + `PrivacyGate`).
pub struct OpenAiCompatibleReasoningAdapter {
    client: LlmClient,
}

impl OpenAiCompatibleReasoningAdapter {
    pub fn from_settings() -> Self {
        Self {
            client: LlmClient::from_settings(),
        }
    }

    pub fn new(client: LlmClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl ReasoningAdapter for OpenAiCompatibleReasoningAdapter {
    async fn refine_idea(
        &self,
        topic: &str,
        project_context: &str,
        constraints: &[String],
    ) -> Result<ReasoningProposal, String> {
        let gate = PrivacyGate::shared();
        if !self.client.can_dispatch(gate) {
            return Err(
                "Collaborative reasoning blocked: configure an LLM provider or disable Local-Only Mode in Settings."
                    .to_string(),
            );
        }

        let safe_context = gate.sanitize_text(project_context);
        let system_prompt = "You are a Principal Software Architect collaborating with Dex. \
             Analyze the user's objective, preserve all stated constraints, and propose a concise, \
             actionable engineering design.";
        let user_prompt = format!(
            "Topic: {}\nConstraints: {}\nProject Context:\n{}",
            topic,
            constraints.join("; "),
            safe_context
        );

        let raw = self.client.complete_chat(system_prompt, &user_prompt).await?;
        Ok(ReasoningProposal {
            summary: topic.to_string(),
            recommended_approach: raw.clone(),
            preserved_constraints: constraints.to_vec(),
            raw_response: raw,
        })
    }
}

/// AntiGravity development-agent handoff adapter.
/// Checks for `agy` CLI availability and creates deterministic `.dex/handoffs/` artifacts
/// with independent `git` + test verification.
pub struct AntiGravityHandoffAdapter;

impl AntiGravityHandoffAdapter {
    pub fn new() -> Self {
        Self
    }

    pub fn build_handoff(
        repo_path: &Path,
        project_identity: &str,
        objective: &str,
        relevant_files: Vec<String>,
        acceptance_criteria: Vec<String>,
    ) -> EngineeringHandoff {
        // Branch from .git/HEAD directly (worktree-aware): avoids spawning
        // git on what may be a slow/network filesystem during handoff
        // construction in async contexts.
        let branch = current_branch_from_head(repo_path);

        let now_ms = chrono::Utc::now().timestamp_millis() as u64;
        EngineeringHandoff {
            handoff_id: format!("handoff_{}", uuid::Uuid::new_v4().simple()),
            project_identity: project_identity.to_string(),
            repository_location: repo_path.to_string_lossy().to_string(),
            current_branch: branch,
            objective: objective.to_string(),
            relevant_architecture: String::new(),
            relevant_files,
            constraints: vec![
                "Do not push, merge, or overwrite unrelated changes.".to_string(),
                "Verify all tests pass before marking complete.".to_string(),
            ],
            existing_issues: Vec::new(),
            expected_changes: Vec::new(),
            testing_requirements: vec!["Run project test suite and report exact counts.".to_string()],
            acceptance_criteria,
            risk_level: AutonomyTier::Tier2WorkspaceOperation,
            created_at_ms: now_ms,
        }
    }
}

impl Default for AntiGravityHandoffAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl DevelopmentAgentAdapter for AntiGravityHandoffAdapter {
    fn is_cli_available(&self) -> bool {
        Command::new("agy")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    async fn dispatch_handoff(&self, handoff: &EngineeringHandoff) -> Result<HandoffDispatchResult, String> {
        let repo_path = Path::new(&handoff.repository_location);
        let handoff_dir = repo_path.join(".dex").join("handoffs");
        std::fs::create_dir_all(&handoff_dir)
            .map_err(|e| format!("Failed to create handoff dir: {e}"))?;

        let json_path = handoff_dir.join(format!("{}.json", handoff.handoff_id));
        let md_path = handoff_dir.join(format!("{}.md", handoff.handoff_id));

        let json_str = serde_json::to_string_pretty(handoff).map_err(|e| e.to_string())?;
        std::fs::write(&json_path, json_str)
            .map_err(|e| format!("Failed to write handoff JSON: {e}"))?;

        let md = format!(
            "# Engineering Handoff: {}\n\n\
             - **Handoff ID**: `{}`\n\
             - **Repository**: `{}` (branch `{}`)\n\
             - **Risk Tier**: `{:?}`\n\n\
             ## Objective\n{}\n\n\
             ## Relevant Files\n{}\n\n\
             ## Constraints\n{}\n\n\
             ## Acceptance Criteria\n{}\n",
            handoff.project_identity,
            handoff.handoff_id,
            handoff.repository_location,
            handoff.current_branch,
            handoff.risk_level,
            handoff.objective,
            handoff.relevant_files.iter().map(|f| format!("- `{f}`")).collect::<Vec<_>>().join("\n"),
            handoff.constraints.iter().map(|c| format!("- {c}")).collect::<Vec<_>>().join("\n"),
            handoff.acceptance_criteria.iter().map(|a| format!("- [ ] {a}")).collect::<Vec<_>>().join("\n"),
        );
        std::fs::write(&md_path, md).map_err(|e| format!("Failed to write handoff MD: {e}"))?;

        let mode = if self.is_cli_available() {
            "cli_ready_with_artifact"
        } else {
            "structured_file_handoff"
        };

        Ok(HandoffDispatchResult {
            handoff_id: handoff.handoff_id.clone(),
            mode: mode.to_string(),
            artifact_path: md_path,
            status: "dispatched".to_string(),
        })
    }

    async fn verify_handoff_outcome(
        &self,
        repo_path: &Path,
        verify_cmd: Option<&str>,
    ) -> Result<HandoffVerificationResult, String> {
        let git_out = Command::new("git")
            .args(["status", "--short"])
            .current_dir(repo_path)
            .output()
            .map_err(|e| format!("Failed to run git status: {e}"))?;

        let changed: Vec<String> = String::from_utf8_lossy(&git_out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        if let Some(cmd_str) = verify_cmd {
            let out = if cfg!(target_os = "windows") {
                Command::new("powershell.exe")
                    .args(["-NoProfile", "-NonInteractive", "-Command", cmd_str])
                    .current_dir(repo_path)
                    .output()
            } else {
                Command::new("sh").args(["-c", cmd_str]).current_dir(repo_path).output()
            }
            .map_err(|e| format!("Failed to run verification command: {e}"))?;

            let code = out.status.code().unwrap_or(-1);
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            Ok(HandoffVerificationResult {
                verified: out.status.success(),
                git_changed_files: changed,
                test_exit_code: Some(code),
                test_output_summary: crate::utils::truncate_with_ellipsis(combined.trim(), 1000),
            })
        } else {
            Ok(HandoffVerificationResult {
                verified: !changed.is_empty(),
                git_changed_files: changed,
                test_exit_code: None,
                test_output_summary: "No verification command supplied; checked git status only.".to_string(),
            })
        }
    }
}
