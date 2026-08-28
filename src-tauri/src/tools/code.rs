//! Source Code Editing & Patching Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use std::fs;
use std::path::Path;

pub struct CodeEditTool;

#[async_trait]
impl Tool for CodeEditTool {
    fn id(&self) -> &'static str {
        "code_edit"
    }

    fn name(&self) -> &'static str {
        "Code Edit"
    }

    fn description(&self) -> &'static str {
        "Perform exact string replacements or edits in source code files with single-occurrence verification."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Files
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["path", "target", "replacement"],
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the target file to edit"
                },
                "target": {
                    "type": "string",
                    "description": "Exact text chunk in the file to replace"
                },
                "replacement": {
                    "type": "string",
                    "description": "New replacement content"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let path_str = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'path'".into()))?;
        let target = args
            .get("target")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'target'".into()))?;
        let replacement = args
            .get("replacement")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'replacement'".into()))?;

        let path = Path::new(path_str);
        if !path.exists() {
            return Err(ToolError::ExecutionFailed(format!("File does not exist: {}", path_str)));
        }

        let content = fs::read_to_string(path)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to read file: {e}")))?;

        let matches: Vec<_> = content.match_indices(target).collect();
        if matches.is_empty() {
            return Err(ToolError::ExecutionFailed(format!(
                "Target content not found in file '{}'",
                path_str
            )));
        }
        if matches.len() > 1 {
            return Err(ToolError::ExecutionFailed(format!(
                "Target content matches {} times in '{}'. Please provide more surrounding context to disambiguate.",
                matches.len(),
                path_str
            )));
        }

        let updated = content.replacen(target, replacement, 1);
        fs::write(path, &updated)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to write file: {e}")))?;

        let summary = format!(
            "Successfully edited '{}' (replaced {} chars with {} chars)",
            path_str,
            target.len(),
            replacement.len()
        );

        let data = json!({
            "path": path_str,
            "replaced_bytes": target.len(),
            "new_bytes": replacement.len(),
            "total_file_bytes": updated.len()
        });

        Ok(ToolOutput::with_data(summary, data))
    }
}

pub struct ApplyPatchTool;

#[async_trait]
impl Tool for ApplyPatchTool {
    fn id(&self) -> &'static str {
        "apply_patch"
    }

    fn name(&self) -> &'static str {
        "Apply Code Patch"
    }

    fn description(&self) -> &'static str {
        "Append or prepend content to an existing source file safely."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Files
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["path", "content", "mode"],
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the target file"
                },
                "content": {
                    "type": "string",
                    "description": "Content to append or prepend"
                },
                "mode": {
                    "type": "string",
                    "enum": ["append", "prepend"],
                    "description": "Whether to append to the end or prepend to the beginning"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let path_str = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'path'".into()))?;
        let content = args
            .get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'content'".into()))?;
        let mode = args
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("append");

        let path = Path::new(path_str);
        let existing = if path.exists() {
            fs::read_to_string(path)
                .map_err(|e| ToolError::ExecutionFailed(format!("Failed to read file: {e}")))?
        } else {
            String::new()
        };

        let new_content = if mode == "prepend" {
            format!("{}{}", content, existing)
        } else {
            format!("{}{}", existing, content)
        };

        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        fs::write(path, &new_content)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to write file: {e}")))?;

        let summary = format!(
            "Successfully {}ed {} bytes to '{}'",
            mode,
            content.len(),
            path_str
        );

        Ok(ToolOutput::with_data(
            summary,
            json!({ "path": path_str, "mode": mode, "bytes_written": content.len() }),
        ))
    }
}
