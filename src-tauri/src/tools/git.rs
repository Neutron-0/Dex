//! Git Repository Status & Inspection Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use std::path::Path;
use tokio::process::Command;

pub struct GitStatusTool;

#[async_trait]
impl Tool for GitStatusTool {
    fn id(&self) -> &'static str {
        "git_status"
    }

    fn name(&self) -> &'static str {
        "Git Status & Repository Info"
    }

    fn description(&self) -> &'static str {
        "Inspect active Git branch, staged/unstaged changes, untracked files, and recent commit history."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Files
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "repo_path": {
                    "type": "string",
                    "description": "Optional repository path (defaults to current workspace)"
                }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let repo_path = args.get("repo_path").and_then(|v| v.as_str());

        let mut status_cmd = Command::new("git");
        status_cmd.args(["status", "--porcelain", "-b"]);

        let mut log_cmd = Command::new("git");
        log_cmd.args(["log", "-n", "5", "--oneline"]);

        if let Some(p) = repo_path {
            let path = Path::new(p);
            if path.is_dir() {
                status_cmd.current_dir(path);
                log_cmd.current_dir(path);
            }
        }

        let status_out = status_cmd
            .output()
            .await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to run git status: {e}")))?;

        let log_out = log_cmd
            .output()
            .await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to run git log: {e}")))?;

        let status_str = String::from_utf8_lossy(&status_out.stdout).to_string();
        let log_str = String::from_utf8_lossy(&log_out.stdout).to_string();

        let mut lines = status_str.lines();
        let branch_header = lines.next().unwrap_or("## unknown");
        let changed_files: Vec<String> = lines.map(|l| l.to_string()).collect();

        let summary = format!(
            "Git Repository Status:\nBranch: {}\nChanged Files ({}):\n{}\n\nRecent Commits:\n{}",
            branch_header.trim_start_matches("## "),
            changed_files.len(),
            if changed_files.is_empty() { "Clean working tree".into() } else { changed_files.join("\n") },
            log_str.trim()
        );

        let data = json!({
            "branch": branch_header.trim_start_matches("## "),
            "changed_files": changed_files,
            "recent_commits": log_str.lines().collect::<Vec<_>>()
        });

        Ok(ToolOutput::with_data(summary, data))
    }
}
