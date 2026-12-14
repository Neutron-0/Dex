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
///
/// The same list guards writes and code edits: reading a key is one leak,
/// overwriting it is just as destructive.
pub(crate) fn is_sensitive_path(p: &Path) -> bool {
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

/// Hard cap for read_file/write_file payloads. Without it a goal reading
/// a multi-GB log (or writing a huge model-generated blob) loads/fills
/// memory and disk unbounded — the tool's consumers only ever display a
/// few hundred characters of any file.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

pub fn read_file(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    if is_sensitive_path(p) {
        return Err(format!("Access to sensitive path '{path}' is blocked by policy"));
    }
    if !p.exists() {
        return Err(format!("File '{path}' does not exist"));
    }
    let len = fs::metadata(p)
        .map(|m| m.len())
        .map_err(|e| format!("Failed to stat file: {e}"))?;
    if len > MAX_FILE_BYTES {
        return Err(format!(
            "File '{path}' is {len} bytes, exceeding the {MAX_FILE_BYTES}-byte read cap; narrow the request (e.g. read a specific log section)"
        ));
    }
    fs::read_to_string(p).map_err(|e| format!("Failed to read file: {e}"))
}

pub fn write_file(path: &str, content: &str) -> Result<String, String> {
    if content.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "Refusing to write {} bytes to '{path}': exceeds the {MAX_FILE_BYTES}-byte write cap",
            content.len()
        ));
    }
    let p = Path::new(path);
    // Same policy as read_file: a goal (possibly prompt-injected) must not
    // clobber SSH keys, browser credential stores or Dex's own database.
    if is_sensitive_path(p) {
        return Err(format!(
            "Write to sensitive path '{path}' is blocked by policy"
        ));
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_and_write_caps_reject_oversize_payloads() {
        let dir = std::env::temp_dir().join(format!("dex_files_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.bin");
        let over = vec![b'x'; (MAX_FILE_BYTES + 1) as usize];
        std::fs::write(&big, &over).unwrap();

        let path_str = big.to_string_lossy().to_string();
        let err = read_file(&path_str).unwrap_err();
        assert!(err.contains("read cap"), "unexpected error: {err}");

        let huge = "y".repeat((MAX_FILE_BYTES + 1) as usize);
        let err = write_file(&dir.join("out.txt").to_string_lossy(), &huge).unwrap_err();
        assert!(err.contains("write cap"), "unexpected error: {err}");

        // Under-cap round trip works.
        let small = dir.join("small.txt");
        write_file(&small.to_string_lossy(), "hello")
            .expect("under-cap write must succeed");
        assert_eq!(read_file(&small.to_string_lossy()).unwrap(), "hello");

        // Sensitive paths stay blocked regardless of size.
        let sensitive = dir.join("bridge.token");
        std::fs::write(&sensitive, "dex_0123456789abcdef0123456789abcdef").unwrap();
        assert!(read_file(&sensitive.to_string_lossy()).is_err());
        // The same policy applies to writes: a goal must not clobber a
        // credential store or Dex's own database.
        let err = write_file(&sensitive.to_string_lossy(), "tampered")
            .expect_err("writes to sensitive paths must be blocked");
        assert!(err.contains("sensitive"), "unexpected error: {err}");
        assert_eq!(
            std::fs::read_to_string(&sensitive).unwrap(),
            "dex_0123456789abcdef0123456789abcdef",
            "the blocked write must not have modified the file"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
