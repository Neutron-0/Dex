//! Filesystem Tools

use async_trait::async_trait;
use serde_json::json;
use crate::native::files;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct ReadFileTool;
#[async_trait]
impl Tool for ReadFileTool {
    fn id(&self) -> &'static str { "read_file" }
    fn name(&self) -> &'static str { "Read File" }
    fn description(&self) -> &'static str { "Read the text contents of a file from disk." }
    fn category(&self) -> ToolCategory { ToolCategory::Files }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["path"],
            "properties": { "path": { "type": "string", "description": "Absolute or relative path to file" } }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let path = args.get("path").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'path'".into()))?;
        let raw = files::read_file(path).map_err(ToolError::ExecutionFailed)?;
        // Redact before the content reaches any observation surface (model
        // context, inspector payload): a workspace file can still embed
        // live credentials (`config.json`, fixtures, dumps), and the
        // egress scanner is only the last line of defense — for a local
        // provider there is no egress block at all.
        let content = crate::privacy::SecretRedactor::redact(&raw);
        let summary = if content.len() > 300 {
            format!("Read {} ({} chars):\n{}...", path, content.len(), crate::utils::truncate_str(&content, 300))
        } else {
            format!("Read {}:\n{}", path, content)
        };
        Ok(ToolOutput::with_data(summary, json!({ "path": path, "content": content })))
    }
}

pub struct WriteFileTool;
#[async_trait]
impl Tool for WriteFileTool {
    fn id(&self) -> &'static str { "write_file" }
    fn name(&self) -> &'static str { "Write File" }
    fn description(&self) -> &'static str { "Write text contents to a file on disk (creates parent directories if needed)." }
    fn category(&self) -> ToolCategory { ToolCategory::Files }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["path", "content"],
            "properties": {
                "path": { "type": "string", "description": "File path" },
                "content": { "type": "string", "description": "Text content to write" }
            }
        })
    }
    fn requires_approval(&self, _args: &serde_json::Value) -> bool { true }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let path = args.get("path").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'path'".into()))?;
        let content = args.get("content").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'content'".into()))?;
        let res = files::write_file(path, content).map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(res))
    }
}

pub struct ListDirectoryTool;
#[async_trait]
impl Tool for ListDirectoryTool {
    fn id(&self) -> &'static str { "list_directory" }
    fn name(&self) -> &'static str { "List Directory" }
    fn description(&self) -> &'static str { "List files and subdirectories within a folder." }
    fn category(&self) -> ToolCategory { ToolCategory::Files }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": { "path": { "type": "string", "description": "Directory path (default current dir)" } }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let path = args.get("path").and_then(|v| v.as_str());
        let listing = files::list_directory(path).map_err(ToolError::ExecutionFailed)?;
        // Bound the payload: a directory with 100k entries must not flood
        // IPC/memory (the summary only ever shows 20). True total reported.
        let total = listing.total;
        let summary = format!(
            "Directory contains {} entries{}:\n{}",
            total,
            if listing.truncated {
                " (scan truncated)".to_string()
            } else if total > listing.entries.len() {
                format!(" (showing first {})", listing.entries.len())
            } else {
                String::new()
            },
            listing.entries.iter().take(20).map(|f| format!("- {} [{}]", f.name, if f.is_dir { "DIR" } else { "FILE" })).collect::<Vec<_>>().join("\n")
        );
        Ok(ToolOutput::with_data(summary, serde_json::to_value(&listing.entries).unwrap_or_default()))
    }
}

pub struct SearchFilesTool;
#[async_trait]
impl Tool for SearchFilesTool {
    fn id(&self) -> &'static str { "search_files" }
    fn name(&self) -> &'static str { "Search Files" }
    fn description(&self) -> &'static str { "Search for files matching a name pattern recursively." }
    fn category(&self) -> ToolCategory { ToolCategory::Files }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["pattern"],
            "properties": {
                "pattern": { "type": "string", "description": "Search pattern (case-insensitive)" },
                "root": { "type": "string", "description": "Starting directory" }
            }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let pattern = args.get("pattern").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'pattern'".into()))?;
        let root = args.get("root").and_then(|v| v.as_str());
        let results = files::search_files(pattern, root).map_err(ToolError::ExecutionFailed)?;
        let summary = format!(
            "Found {} matching files for '{}':\n{}",
            results.len(),
            pattern,
            results.iter().take(15).map(|f| format!("- {} ({} bytes)", f.path, f.size_bytes)).collect::<Vec<_>>().join("\n")
        );
        Ok(ToolOutput::with_data(summary, serde_json::to_value(&results).unwrap_or_default()))
    }
}
