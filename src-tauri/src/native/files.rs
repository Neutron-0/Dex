//! Filesystem operations

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
}

/// Paths the read_file tool must never expose to the model, even though it
/// is nominally a local tool: a prompt-injected goal should not harvest
/// credentials, Dex's own bridge token, or browser secret stores.
fn is_sensitive_path(p: &Path) -> bool {
    let lower = p.to_string_lossy().to_ascii_lowercase().replace('/', "\\");
    let segments: Vec<&str> = lower.split('\\').collect();
    let file_name = segments.last().copied().unwrap_or("");

    const DENY_NAMES: &[&str] = &[
        "bridge.token",
        "dex.db",
        "id_rsa",
        "id_ed25519",
        "id_ecdsa",
        "id_dsa",
        "login data",
        "cookies",
        "credentials",
        ".credentials.json",
    ];
    if DENY_NAMES.contains(&file_name) {
        return true;
    }
    if file_name.ends_with(".pem")
        || file_name.ends_with(".key")
        || file_name.ends_with(".pfx")
        || file_name.ends_with(".p12")
        || file_name.ends_with(".keystore")
    {
        return true;
    }
    const DENY_SEGMENTS: &[&str] = &[".ssh", ".aws", ".gnupg", ".azure", ".config\\gcloud"];
    segments.iter().any(|s| DENY_SEGMENTS.contains(s))
        || DENY_SEGMENTS.iter().any(|d| lower.contains(d))
}

pub fn read_file(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    if is_sensitive_path(p) {
        return Err(format!("Access to sensitive path '{path}' is blocked by policy"));
    }
    if !p.exists() {
        return Err(format!("File '{path}' does not exist"));
    }
    fs::read_to_string(p).map_err(|e| format!("Failed to read file: {e}"))
}

pub fn write_file(path: &str, content: &str) -> Result<String, String> {
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(p, content)
        .map(|_| format!("Successfully wrote {} bytes to {path}", content.len()))
        .map_err(|e| format!("Failed to write file: {e}"))
}

pub fn list_directory(path: Option<&str>) -> Result<Vec<FileEntry>, String> {
    let root = path
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    let read = fs::read_dir(&root).map_err(|e| format!("Failed to list directory: {e}"))?;
    let mut out = Vec::new();

    for entry in read.flatten() {
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        out.push(FileEntry {
            name: entry.file_name().to_string_lossy().to_string(),
            path: entry.path().to_string_lossy().to_string(),
            is_dir,
            size_bytes,
        });
    }

    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

pub fn search_files(pattern: &str, root: Option<&str>) -> Result<Vec<FileEntry>, String> {
    let base = root
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    let pattern_lower = pattern.to_lowercase();
    let mut results = Vec::new();
    walk_dir(&base, &pattern_lower, &mut results, 0, 100);
    Ok(results)
}

fn walk_dir(dir: &Path, pattern: &str, out: &mut Vec<FileEntry>, depth: usize, max_results: usize) {
    if depth > 8 || out.len() >= max_results {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let is_dir = path.is_dir();

            if name.to_lowercase().contains(pattern) {
                let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push(FileEntry {
                    name: name.clone(),
                    path: path.to_string_lossy().to_string(),
                    is_dir,
                    size_bytes,
                });
                if out.len() >= max_results {
                    return;
                }
            }

            if is_dir && !name.starts_with('.') && name != "node_modules" && name != "target" {
                walk_dir(&path, pattern, out, depth + 1, max_results);
            }
        }
    }
}
