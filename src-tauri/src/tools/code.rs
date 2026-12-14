//! Source Code Editing & Patching Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use async_trait::async_trait;
use serde_json::json;
use std::fs;
use std::path::Path;

pub struct CodeEditTool;

/// Read a file for editing with the same size cap as read_file
/// (native::files::MAX_FILE_BYTES) so a huge file cannot be loaded
/// unbounded into memory by an edit/patch step.
fn read_capped(path: &Path) -> Result<String, ToolError> {
    let len = fs::metadata(path)
        .map_err(|e| ToolError::ExecutionFailed(format!("Failed to stat file: {e}")))?
        .len();
    if len > crate::native::files::MAX_FILE_BYTES {
        return Err(ToolError::ExecutionFailed(format!(
            "File '{}' is {len} bytes, exceeding the {}-byte edit cap",
            path.display(),
            crate::native::files::MAX_FILE_BYTES
        )));
    }
    crate::native::files::read_verified(path)
        .map_err(|e| ToolError::ExecutionFailed(format!("Failed to read file: {e}")))
}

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
        // Resolve to the concrete object so the policy check and the I/O
        // refer to the same file: a symlink or junction cannot be swapped
        // between the check and the write.
        let resolved = crate::native::files::resolve_path(path_str)
            .map_err(ToolError::ExecutionFailed)?;
        // Same policy as read_file: an edit must not rewrite SSH keys,
        // browser credential stores or Dex's own database.
        if crate::native::files::path_is_blocked(&resolved) {
            return Err(ToolError::PermissionDenied(format!(
                "Editing sensitive path '{path_str}' is blocked by policy"
            )));
        }

        let content = read_capped(&resolved)?;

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

        if replacement.len() > crate::native::files::MAX_FILE_BYTES as usize {
            return Err(ToolError::InvalidArguments(format!(
                "Replacement of {} bytes exceeds the {}-byte cap",
                replacement.len(),
                crate::native::files::MAX_FILE_BYTES
            )));
        }
        let updated = content.replacen(target, replacement, 1);
        if updated.len() > crate::native::files::MAX_FILE_BYTES as usize {
            return Err(ToolError::ExecutionFailed(format!(
                "Edited file would be {} bytes, exceeding the {}-byte cap",
                updated.len(),
                crate::native::files::MAX_FILE_BYTES
            )));
        }
        crate::native::files::write_verified(&resolved, &updated)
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
        "Apply intelligent fuzzy code patch or <<<<<<< SEARCH / ======= / >>>>>>> REPLACE blocks with whitespace and line drift tolerance."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::Files
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["path"],
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the target file to patch"
                },
                "patch": {
                    "type": "string",
                    "description": "Fuzzy patch content with <<<<<<< SEARCH ... ======= ... >>>>>>> REPLACE blocks, or unified diff"
                },
                "content": {
                    "type": "string",
                    "description": "Content for append/prepend fallback mode"
                },
                "mode": {
                    "type": "string",
                    "enum": ["patch", "append", "prepend"],
                    "description": "Patch application mode (defaults to 'patch' if patch argument provided)"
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

        // Resolve first (see `native::files::resolve_path`) so the policy
        // check and the patch write address the same object.
        let resolved = crate::native::files::resolve_path(path_str)
            .map_err(ToolError::ExecutionFailed)?;

        // Same policy as read_file/code_edit: no patching of credential
        // stores, key material or Dex's own database.
        if crate::native::files::path_is_blocked(&resolved) {
            return Err(ToolError::PermissionDenied(format!(
                "Patching sensitive path '{path_str}' is blocked by policy"
            )));
        }

        // Check if full patch format is provided
        if let Some(patch_str) = args.get("patch").and_then(|v| v.as_str()) {
            if patch_str.len() > crate::native::files::MAX_FILE_BYTES as usize {
                return Err(ToolError::InvalidArguments(format!(
                    "Patch of {} bytes exceeds the {}-byte cap",
                    patch_str.len(),
                    crate::native::files::MAX_FILE_BYTES
                )));
            }
            if !resolved.exists() {
                return Err(ToolError::ExecutionFailed(format!("File does not exist to patch: {}", path_str)));
            }

            let existing = read_capped(&resolved)?;

            let (updated, hunks_applied) = apply_fuzzy_patch(&existing, patch_str)
                .map_err(ToolError::ExecutionFailed)?;

            if updated.len() > crate::native::files::MAX_FILE_BYTES as usize {
                return Err(ToolError::ExecutionFailed(format!(
                    "Patched file would be {} bytes, exceeding the {}-byte cap",
                    updated.len(),
                    crate::native::files::MAX_FILE_BYTES
                )));
            }
            crate::native::files::write_verified(&resolved, &updated)
                .map_err(|e| ToolError::ExecutionFailed(format!("Failed to write patched file: {e}")))?;

            let summary = format!(
                "Successfully applied {} patch hunk(s) to '{}'",
                hunks_applied, path_str
            );

            return Ok(ToolOutput::with_data(
                summary,
                json!({
                    "path": path_str,
                    "hunks_applied": hunks_applied,
                    "original_bytes": existing.len(),
                    "new_bytes": updated.len()
                }),
            ));
        }

        // Fallback: Append/Prepend mode
        let content = args
            .get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'patch' or 'content'".into()))?;
        let mode = args
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("append");

        let existing = if resolved.exists() {
            read_capped(&resolved)?
        } else {
            String::new()
        };

        if content.len() > crate::native::files::MAX_FILE_BYTES as usize {
            return Err(ToolError::InvalidArguments(format!(
                "Content of {} bytes exceeds the {}-byte cap",
                content.len(),
                crate::native::files::MAX_FILE_BYTES
            )));
        }
        let new_content = if mode == "prepend" {
            format!("{}{}", content, existing)
        } else {
            format!("{}{}", existing, content)
        };
        if new_content.len() > crate::native::files::MAX_FILE_BYTES as usize {
            return Err(ToolError::ExecutionFailed(format!(
                "Resulting file would be {} bytes, exceeding the {}-byte cap",
                new_content.len(),
                crate::native::files::MAX_FILE_BYTES
            )));
        }

        if let Some(parent) = resolved.parent() {
            let _ = fs::create_dir_all(parent);
        }

        crate::native::files::write_verified(&resolved, &new_content)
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

/// Applies one or more search/replace hunks to source text with line ending and whitespace tolerance
pub fn apply_fuzzy_patch(original: &str, patch: &str) -> Result<(String, usize), String> {
    let mut current = original.replace("\r\n", "\n");
    let clean_patch = patch.replace("\r\n", "\n");

    let mut hunks_applied = 0;

    // Pattern 1: <<<<<<< SEARCH ... ======= ... >>>>>>> REPLACE
    if clean_patch.contains("<<<<<<< SEARCH") {
        let parts: Vec<&str> = clean_patch.split("<<<<<<< SEARCH").collect();
        for part in parts.iter().skip(1) {
            let sep_idx = part.find("=======").ok_or_else(|| "Malformed patch: missing '=======' in hunk".to_string())?;
            let end_idx = part.find(">>>>>>> REPLACE").ok_or_else(|| "Malformed patch: missing '>>>>>>> REPLACE' in hunk".to_string())?;
            // Marker order matters: slicing with start > end panics.
            if end_idx < sep_idx + 7 {
                return Err("Malformed patch: '>>>>>>> REPLACE' appears before '=======' in hunk".to_string());
            }

            let search_chunk = part[..sep_idx].trim_start_matches('\n').trim_end_matches('\n');
            let replace_chunk = part[sep_idx + 7..end_idx].trim_start_matches('\n').trim_end_matches('\n');

            // 1. Try exact match
            if let Some(pos) = current.find(search_chunk) {
                current.replace_range(pos..pos + search_chunk.len(), replace_chunk);
                hunks_applied += 1;
                continue;
            }

            // 2. Try trimmed line-by-line match with indentation drift tolerance
            let search_lines: Vec<&str> = search_chunk.lines().map(str::trim).collect();
            let current_lines: Vec<&str> = current.lines().collect();

            let mut matched_start = None;
            let mut matched_end = None;

            if !search_lines.is_empty() && search_lines.len() <= current_lines.len() {
                let last_start = current_lines.len() - search_lines.len();
                for i in 0..=last_start {
                    // The fuzzy scan is O(lines × search_lines) per hunk on
                    // up to an 8 MiB file; observe Stop promptly instead of
                    // grinding through a hostile patch shape.
                    if i % 4096 == 0 {
                        crate::cancel::check()?;
                    }
                    let mut matches = true;
                    for (j, s_line) in search_lines.iter().enumerate() {
                        if current_lines[i + j].trim() != *s_line {
                            matches = false;
                            break;
                        }
                    }
                    if matches {
                        matched_start = Some(i);
                        matched_end = Some(i + search_lines.len());
                        break;
                    }
                }
            }

            if let (Some(start), Some(end)) = (matched_start, matched_end) {
                let mut new_lines = Vec::new();
                for (idx, line) in current_lines.iter().enumerate() {
                    if idx == start {
                        for r_line in replace_chunk.lines() {
                            new_lines.push(r_line.to_string());
                        }
                    } else if idx >= start && idx < end {
                        // skip replaced lines
                    } else {
                        new_lines.push(line.to_string());
                    }
                }
                current = new_lines.join("\n");
                hunks_applied += 1;
            } else {
                return Err(format!(
                    "Search block not found in target file:\n{}",
                    search_chunk
                ));
            }
        }

        return Ok((current, hunks_applied));
    }

    // Direct string replacement fallback if not in <<<<<<< SEARCH format
    if let Some(_pos) = clean_patch.find("--- a/") {
        // Unified diff format placeholder
        return Err("Unified diff with header detected; please supply <<<<<<< SEARCH / ======= / >>>>>>> REPLACE blocks".to_string());
    }

    Err("Invalid patch format: expected <<<<<<< SEARCH ... ======= ... >>>>>>> REPLACE blocks".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_apply_fuzzy_patch_exact() {
        let code = "fn hello() {\n    println!(\"world\");\n}\n";
        let patch = "<<<<<<< SEARCH\n    println!(\"world\");\n=======\n    println!(\"dex\");\n>>>>>>> REPLACE";
        let (res, count) = apply_fuzzy_patch(code, patch).unwrap();
        assert_eq!(count, 1);
        assert!(res.contains("dex"));
        assert!(!res.contains("world"));
    }

    #[test]
    fn test_apply_fuzzy_patch_whitespace_drift() {
        let code = "fn test() {\r\n        let a = 1;\r\n        let b = 2;\r\n}\r\n";
        let patch = "<<<<<<< SEARCH\n    let a = 1;\n    let b = 2;\n=======\n    let c = 3;\n>>>>>>> REPLACE";
        let (res, count) = apply_fuzzy_patch(code, patch).unwrap();
        assert_eq!(count, 1);
        assert!(res.contains("let c = 3;"));
    }

    #[test]
    fn test_apply_fuzzy_patch_search_longer_than_file_errors_not_panics() {
        let code = "only one line\n";
        let patch = "<<<<<<< SEARCH\nline a\nline b\nline c\n=======\nreplacement\n>>>>>>> REPLACE";
        let res = apply_fuzzy_patch(code, patch);
        assert!(res.is_err(), "oversized SEARCH block must error, not panic");
    }

    #[test]
    fn test_apply_fuzzy_patch_reversed_markers_errors_not_panics() {
        let code = "fn f() {}\n";
        let patch = "<<<<<<< SEARCH\nfn f() {}\n>>>>>>> REPLACE\n=======\nfn g() {}\n";
        let res = apply_fuzzy_patch(code, patch);
        assert!(res.is_err(), "out-of-order markers must error, not panic");
    }
}
