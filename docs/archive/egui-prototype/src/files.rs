//! Sandboxed file system operations for user-accessible directories.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_READ_BYTES: usize = 120_000; // ~120 KB limit to prevent token blowups

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
}

/// Retrieve default safe directories (Desktop, Documents, Downloads, User Profile).
pub fn safe_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(user_dir) = dirs::home_dir() {
        roots.push(user_dir.clone());
        if let Some(desktop) = dirs::desktop_dir() {
            roots.push(desktop);
        }
        if let Some(documents) = dirs::document_dir() {
            roots.push(documents);
        }
        if let Some(downloads) = dirs::download_dir() {
            roots.push(downloads);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    roots
}

fn clean_path_str(p: &Path) -> String {
    let s = p.to_string_lossy().to_lowercase();
    s.trim_start_matches(r"\\?\").to_string()
}

/// Verify if a target path is allowed under safe root directories.
pub fn is_safe_path(target: &Path) -> bool {
    // Normalization: resolve canonical if exists, or normalize parent
    let normalized = if target.exists() {
        match fs::canonicalize(target) {
            Ok(p) => p,
            Err(_) => target.to_path_buf(),
        }
    } else if let Some(parent) = target.parent() {
        if parent.exists() {
            match fs::canonicalize(parent) {
                Ok(p) => p.join(target.file_name().unwrap_or_default()),
                Err(_) => target.to_path_buf(),
            }
        } else {
            target.to_path_buf()
        }
    } else {
        target.to_path_buf()
    };

    let target_str = clean_path_str(&normalized);
    for root in safe_roots() {
        let root_str = clean_path_str(&root);
        if target_str.starts_with(&root_str) {
            return true;
        }
    }
    false
}

/// Resolve user-provided string to an absolute path.
fn resolve_path(input: &str) -> Result<PathBuf, String> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err("File path cannot be empty".to_string());
    }

    let path = if raw.starts_with('~') {
        if let Some(home) = dirs::home_dir() {
            home.join(raw.trim_start_matches("~\\").trim_start_matches("~/"))
        } else {
            PathBuf::from(raw)
        }
    } else if raw.eq_ignore_ascii_case("desktop") {
        dirs::desktop_dir().unwrap_or_else(|| PathBuf::from("."))
    } else if raw.eq_ignore_ascii_case("documents") {
        dirs::document_dir().unwrap_or_else(|| PathBuf::from("."))
    } else if raw.eq_ignore_ascii_case("downloads") {
        dirs::download_dir().unwrap_or_else(|| PathBuf::from("."))
    } else {
        PathBuf::from(raw)
    };

    let abs_path = if path.is_absolute() {
        path
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(path),
            Err(_) => path,
        }
    };

    if !is_safe_path(&abs_path) {
        return Err(format!(
            "Access denied: Path '{}' is outside allowed user folders (Desktop, Documents, Downloads, Home).",
            abs_path.display()
        ));
    }

    Ok(abs_path)
}

/// Read text file content with safety limits.
pub fn read_file(path_str: &str) -> Result<String, String> {
    let path = resolve_path(path_str)?;
    if !path.exists() {
        return Err(format!("File not found: {}", path.display()));
    }
    if path.is_dir() {
        return Err(format!("'{}' is a directory, not a file. Use list_directory instead.", path.display()));
    }

    let metadata = fs::metadata(&path).map_err(|e| format!("Failed to read metadata: {e}"))?;
    if metadata.len() as usize > MAX_READ_BYTES {
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read file: {e}"))?;
        let truncated: String = content.chars().take(MAX_READ_BYTES / 4).collect();
        return Ok(format!("{truncated}\n\n[... Truncated: file exceeds {} KB limit ...]", MAX_READ_BYTES / 1000));
    }

    fs::read_to_string(&path).map_err(|e| format!("Failed to read file: {e}"))
}

/// Write text content to a file (creating parent dirs if needed).
pub fn write_file(path_str: &str, content: &str) -> Result<String, String> {
    let path = resolve_path(path_str)?;
    if let Some(parent) = path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create directories: {e}"))?;
        }
    }
    fs::write(&path, content).map_err(|e| format!("Failed to write file: {e}"))?;
    Ok(format!("Successfully wrote {} bytes to {}", content.len(), path.display()))
}

/// Append text content to a file.
pub fn append_to_file(path_str: &str, content: &str) -> Result<String, String> {
    let path = resolve_path(path_str)?;
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("Failed to open file for appending: {e}"))?;
    file.write_all(content.as_bytes())
        .map_err(|e| format!("Failed to append to file: {e}"))?;
    Ok(format!("Successfully appended {} bytes to {}", content.len(), path.display()))
}

/// List items in a directory.
pub fn list_directory(path_str: Option<&str>) -> Result<Vec<FileInfo>, String> {
    let target_dir = match path_str {
        Some(p) if !p.trim().is_empty() => resolve_path(p)?,
        _ => dirs::desktop_dir().unwrap_or_else(|| PathBuf::from(".")),
    };

    if !target_dir.exists() {
        return Err(format!("Directory not found: {}", target_dir.display()));
    }
    if !target_dir.is_dir() {
        return Err(format!("'{}' is a file, not a directory.", target_dir.display()));
    }

    let entries = fs::read_dir(&target_dir).map_err(|e| format!("Failed to read directory: {e}"))?;
    let mut results = Vec::new();

    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = p.is_dir();
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);

        results.push(FileInfo {
            name,
            path: p.to_string_lossy().to_string(),
            is_dir,
            size_bytes,
        });
    }

    results.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(results)
}

/// Search files by filename pattern within safe user folders.
pub fn search_files(query: &str, dir_str: Option<&str>) -> Result<Vec<FileInfo>, String> {
    let search_dir = match dir_str {
        Some(d) if !d.trim().is_empty() => resolve_path(d)?,
        _ => dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")),
    };

    let q = query.to_lowercase();
    let mut matches = Vec::new();
    let mut stack = vec![search_dir];
    let mut visited_count = 0;

    while let Some(current) = stack.pop() {
        visited_count += 1;
        if visited_count > 1500 {
            // Safety guard against massive directory tree traversals
            break;
        }

        if let Ok(entries) = fs::read_dir(&current) {
            for entry in entries.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let is_dir = p.is_dir();

                // Skip hidden folders / system dirs (.git, node_modules, AppData)
                if name.starts_with('.') || name == "node_modules" || name.eq_ignore_ascii_case("appdata") {
                    continue;
                }

                if name.to_lowercase().contains(&q) {
                    let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    matches.push(FileInfo {
                        name: name.clone(),
                        path: p.to_string_lossy().to_string(),
                        is_dir,
                        size_bytes,
                    });
                    if matches.len() >= 30 {
                        return Ok(matches);
                    }
                }

                if is_dir {
                    stack.push(p);
                }
            }
        }
    }

    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_roots_contain_user_dirs() {
        let roots = safe_roots();
        assert!(!roots.is_empty());
    }

    #[test]
    fn safe_path_enforcement() {
        if let Some(desktop) = dirs::desktop_dir() {
            assert!(is_safe_path(&desktop));
            assert!(is_safe_path(&desktop.join("test.txt")));
        }
        // Windows system directory should be rejected
        let win_dir = PathBuf::from("C:\\Windows\\System32");
        assert!(!is_safe_path(&win_dir));
    }

    #[test]
    fn file_write_read_roundtrip() {
        let temp_file = std::env::temp_dir().join("dex_test_file.txt");
        // Safe check for temp dir
        if is_safe_path(&temp_file) || dirs::home_dir().is_some() {
            let user_test_file = dirs::home_dir().unwrap().join("dex_temp_test.txt");
            let write_res = write_file(&user_test_file.to_string_lossy(), "Hello Dex!");
            if write_res.is_ok() {
                let read_res = read_file(&user_test_file.to_string_lossy()).unwrap();
                assert_eq!(read_res, "Hello Dex!");
                let _ = fs::remove_file(user_test_file);
            }
        }
    }
}
