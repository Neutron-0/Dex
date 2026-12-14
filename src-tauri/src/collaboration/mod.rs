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
        // Bounded probe: a hung `agy` must not block the calling async
        // runtime thread indefinitely.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ok = Command::new("agy")
                .arg("--version")
                .stdin(std::process::Stdio::null())
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            let _ = tx.send(ok);
        });
        rx.recv_timeout(std::time::Duration::from_secs(3))
            .unwrap_or(false)
    }

    async fn dispatch_handoff(&self, handoff: &EngineeringHandoff) -> Result<HandoffDispatchResult, String> {
        // The id becomes a filename (`{id}.json` / `{id}.md`): reject
        // anything that is not a plain filename stem so a crafted id
        // (`../x`) cannot write outside `.dex/handoffs/`.
        if handoff.handoff_id.is_empty()
            || handoff.handoff_id.len() > 128
            || !handoff
                .handoff_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(format!(
                "Invalid handoff id '{}': must be 1-128 chars of [A-Za-z0-9_-]",
                handoff.handoff_id
            ));
        }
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
        // Bounded async subprocess execution (same pattern as the terminal
        // tool): std Command::output here blocked a runtime thread with no
        // timeout and unbounded capture.
        async fn run_bounded(
            mut cmd: tokio::process::Command,
            timeout_secs: u64,
        ) -> Result<(std::process::ExitStatus, String, String), String> {
            use std::sync::atomic::AtomicUsize;
            use std::sync::{Arc, Mutex};
            cmd.kill_on_drop(true);
            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Failed to spawn verification process: {e}"))?;
            let stdout_buf = Arc::new(Mutex::new(Vec::new()));
            let stderr_buf = Arc::new(Mutex::new(Vec::new()));
            let stdout_total = Arc::new(AtomicUsize::new(0));
            let stderr_total = Arc::new(AtomicUsize::new(0));
            let out_task = child.stdout.take().map(|pipe| {
                tokio::spawn(crate::utils::drain_capped(
                    pipe,
                    stdout_buf.clone(),
                    stdout_total.clone(),
                    1_000_000,
                ))
            });
            let err_task = child.stderr.take().map(|pipe| {
                tokio::spawn(crate::utils::drain_capped(
                    pipe,
                    stderr_buf.clone(),
                    stderr_total.clone(),
                    1_000_000,
                ))
            });
            let status = match tokio::time::timeout(
                std::time::Duration::from_secs(timeout_secs),
                child.wait(),
            )
            .await
            {
                Ok(Ok(s)) => s,
                Ok(Err(e)) => return Err(format!("Verification process failed: {e}")),
                Err(_) => {
                    if let Some(t) = &out_task {
                        t.abort();
                    }
                    if let Some(t) = &err_task {
                        t.abort();
                    }
                    return Err(format!(
                        "Verification command timed out after {timeout_secs}s"
                    ));
                }
            };
            for task in [out_task, err_task].into_iter().flatten() {
                let _ = tokio::time::timeout(std::time::Duration::from_secs(1), task).await;
            }
            let stdout = String::from_utf8_lossy(
                &stdout_buf.lock().unwrap_or_else(|e| e.into_inner()),
            )
            .into_owned();
            let stderr = String::from_utf8_lossy(
                &stderr_buf.lock().unwrap_or_else(|e| e.into_inner()),
            )
            .into_owned();
            Ok((status, stdout, stderr))
        }

        let mut git_cmd = tokio::process::Command::new("git");
        git_cmd.args(["status", "--short"]).current_dir(repo_path);
        git_cmd.stdin(std::process::Stdio::null());
        git_cmd.stdout(std::process::Stdio::piped());
        git_cmd.stderr(std::process::Stdio::piped());
        let (_git_status, git_stdout, _git_stderr) = run_bounded(git_cmd, 30).await?;

        let changed: Vec<String> = git_stdout
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .take(500)
            .collect();

        if let Some(cmd_str) = verify_cmd {
            let mut cmd = if cfg!(target_os = "windows") {
                let mut c = tokio::process::Command::new("powershell.exe");
                c.args(["-NoProfile", "-NonInteractive", "-Command", cmd_str]);
                c
            } else {
                let mut c = tokio::process::Command::new("sh");
                c.args(["-c", cmd_str]);
                c
            };
            cmd.current_dir(repo_path);
            cmd.stdin(std::process::Stdio::null());
            cmd.stdout(std::process::Stdio::piped());
            cmd.stderr(std::process::Stdio::piped());
            let (status, stdout, stderr) = run_bounded(cmd, 120).await?;

            let code = status.code().unwrap_or(-1);
            let combined = format!("{}\n{}", stdout, stderr);
            Ok(HandoffVerificationResult {
                verified: status.success(),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn handoff_with_id(id: &str, repo: &Path) -> EngineeringHandoff {
        let mut h = AntiGravityHandoffAdapter::build_handoff(
            repo,
            "test-project",
            "test objective",
            Vec::new(),
            Vec::new(),
        );
        h.handoff_id = id.to_string();
        h
    }

    #[tokio::test]
    async fn dispatch_rejects_traversal_handoff_ids() {
        let adapter = AntiGravityHandoffAdapter::new();
        let repo = std::env::temp_dir();
        for bad in ["../evil", "..\\evil", "a/b", "a\\b", "", "has space", "semi;colon"] {
            let h = handoff_with_id(bad, &repo);
            let err = adapter
                .dispatch_handoff(&h)
                .await
                .expect_err("traversal id must be rejected");
            assert!(err.contains("Invalid handoff id"), "{bad}: {err}");
        }
    }

    #[tokio::test]
    async fn dispatch_accepts_uuid_shaped_ids() {
        let dir = std::env::temp_dir().join(format!("dex-handoff-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let adapter = AntiGravityHandoffAdapter::new();
        let h = handoff_with_id("handoff_0123456789abcdef0123456789abcdef", &dir);
        let res = adapter
            .dispatch_handoff(&h)
            .await
            .expect("valid id must dispatch");
        assert!(res.artifact_path.exists(), "handoff artifact must exist");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
