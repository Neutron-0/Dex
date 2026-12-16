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
    let raw_file_name = segments.last().copied().unwrap_or("");
    // Windows strips trailing dots and spaces from a file name, so
    // "bridge.token." and "bridge.token " both address the protected file.
    let file_name = raw_file_name.trim_end_matches(['.', ' ']);

    const DENY_NAMES: &[&str] = &[
        "bridge.token",
        "bridge.goal.token",
        "bridge.read.token",
        "dex.db",
        "id_rsa",
        "id_ed25519",
        "id_ecdsa",
        "id_dsa",
        "login data",
        "local state",
        "web data",
        "cookies",
        "credentials",
        ".credentials.json",
        "auth.json",
        ".git-credentials",
    ];
    if DENY_NAMES.contains(&file_name) {
        return true;
    }
    // Env files hold live credentials by design. Templates/examples are
    // the documented-safe shapes and stay readable; every real variant
    // (`.env`, `.env.local`, `production.env`) is blocked.
    let is_env_example = ["example", "sample", "template", "dist"]
        .iter()
        .any(|suffix| file_name.ends_with(&format!(".{suffix}")));
    if !is_env_example
        && (file_name == ".env"
            || file_name.starts_with(".env.")
            || file_name.ends_with(".env"))
    {
        return true;
    }
    // Any *.token credential file (bridge tokens, OAuth dumps, …).
    if file_name.ends_with(".token") {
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

/// True when the path addresses an NTFS alternate data stream
/// (`file.txt:stream`, `bridge.token::$DATA`). Windows opens the default
/// stream, so a name-based deny list alone can be bypassed with `::$DATA`.
fn has_alternate_data_stream(p: &Path) -> bool {
    let raw = p.to_string_lossy().replace('/', "\\");
    let raw = strip_verbatim_prefix(&raw);
    let after_drive = if raw.len() >= 2 && raw.as_bytes()[1] == b':' {
        &raw[2..]
    } else {
        &raw[..]
    };
    after_drive.contains(':')
}

/// Remove the Windows verbatim path prefixes (`\\?\C:\...`, `\\?\UNC\...`).
///
/// `std::fs::canonicalize` returns a verbatim path on Windows. Its `?:` is
/// part of the prefix, not an alternate data stream, so the prefix has to
/// come off before the stream check runs.
fn strip_verbatim_prefix(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("\\\\?\\UNC\\") {
        format!("\\\\{rest}")
    } else if let Some(rest) = raw.strip_prefix("\\\\?\\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

/// Full sensitive-path decision used by every file tool.
///
/// 1. name/segment deny list on the raw path,
/// 2. alternate-data-stream rejection,
/// 3. re-check of the canonicalized path (catches symlinks, junctions and
///    8.3 short names that resolve to a protected file).
pub(crate) fn path_is_blocked(p: &Path) -> bool {
    if is_sensitive_path(p) || has_alternate_data_stream(p) {
        return true;
    }
    // Canonicalize the file itself, or its parent plus file name when the
    // file does not exist yet (a write target).
    let canonical = fs::canonicalize(p).unwrap_or_else(|_| {
        match (p.parent(), p.file_name()) {
            (Some(parent), Some(name)) => fs::canonicalize(parent)
                .map(|real_parent| real_parent.join(name))
                .unwrap_or_else(|_| p.to_path_buf()),
            _ => p.to_path_buf(),
        }
    });
    canonical != p && (is_sensitive_path(&canonical) || has_alternate_data_stream(&canonical))
}

/// Hard cap for read_file/write_file payloads. Without it a goal reading
/// a multi-GB log (or writing a huge model-generated blob) loads/fills
/// memory and disk unbounded — the tool's consumers only ever display a
/// few hundred characters of any file.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Resolve a path to the concrete object it names.
///
/// The canonical form is used for the actual I/O so that the policy check
/// and the read/write refer to the same object. Without this, a junction or
/// symlink swapped between the check and the open could redirect the access
/// (check/use race).
pub(crate) fn resolve_path(path: &str) -> Result<PathBuf, String> {
    let p = Path::new(path);
    if let Ok(real) = fs::canonicalize(p) {
        return Ok(real);
    }
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(name)) => match fs::canonicalize(parent) {
            Ok(real_parent) => Ok(real_parent.join(name)),
            // Parent does not exist: keep the original path (the write will
            // create it) but refuse a path that escapes via "..".
            Err(_) => {
                let normalized = lexical_normalize(p);
                if normalized
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
                {
                    return Err(format!("Refusing to resolve path '{path}'"));
                }
                Ok(normalized)
            }
        },
        _ => Ok(p.to_path_buf()),
    }
}

/// Lexical `.`/`..` resolution (no filesystem access).
/// Preserves leading/unpoppable `..` components so `resolve_path` can reject
/// relative traversals when no ancestor exists on disk.
fn lexical_normalize(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => out.push(comp.as_os_str()),
            },
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Final filesystem path of an open handle (Windows), for binding policy
/// checks to the object actually opened. `None` on other platforms or on
/// API failure (callers then rely on the resolved-path check only).
fn final_path_of_handle(file: &fs::File) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{GetFinalPathNameByHandleW, FILE_NAME_NORMALIZED};
        let mut buf = vec![0u16; 32_768];
        let n = unsafe {
            GetFinalPathNameByHandleW(
                HANDLE(file.as_raw_handle()),
                &mut buf,
                FILE_NAME_NORMALIZED,
            )
        };
        if n == 0 || n as usize >= buf.len() {
            return None;
        }
        return Some(PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])));
    }
    #[allow(unreachable_code)]
    {
        let _ = file;
        None
    }
}

fn normalize_for_compare(p: &Path) -> String {
    strip_verbatim_prefix(&p.to_string_lossy().replace('/', "\\")).to_ascii_lowercase()
}

/// Verify an open handle addresses exactly the policy-checked path.
/// This closes the check/use race: the handle pins the file object, and
/// its final path is compared against the resolved (canonicalized) path
/// that `path_is_blocked` approved. A symlink/junction swapped in after
/// the check makes the paths diverge and the I/O is refused.
fn verify_handle_path(file: &fs::File, expected: &Path) -> Result<(), String> {
    if let Some(final_path) = final_path_of_handle(file) {
        if path_is_blocked(&final_path) {
            return Err(format!(
                "Access to sensitive path '{}' is blocked by policy",
                final_path.display()
            ));
        }
        if normalize_for_compare(&final_path) != normalize_for_compare(expected) {
            return Err(format!(
                "Refusing I/O: opened file resolves to '{}', not the checked path '{}' (possible symlink swap)",
                final_path.display(),
                expected.display()
            ));
        }
    }
    Ok(())
}

/// Read a file through a verified handle (see `verify_handle_path`),
/// enforcing the read cap while reading (a file growing past the stat
/// check is still bounded).
pub(crate) fn read_verified(resolved: &Path) -> Result<String, String> {
    use std::io::Read;
    let file =
        fs::File::open(resolved).map_err(|e| format!("Failed to read file: {e}"))?;
    verify_handle_path(&file, resolved)?;
    let mut content = String::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut content)
        .map_err(|e| format!("Failed to read file: {e}"))?;
    if content.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "File '{}' exceeds the {MAX_FILE_BYTES}-byte read cap",
            resolved.display()
        ));
    }
    Ok(content)
}

/// Write through a verified handle: the file is created/truncated via the
/// handle first, its final path is verified against the checked resolved
/// path, and only then are bytes written — through that same handle.
pub(crate) fn write_verified(resolved: &Path, content: &str) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = resolved.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(resolved)
        .map_err(|e| format!("Failed to write file: {e}"))?;
    verify_handle_path(&file, resolved)?;
    file.write_all(content.as_bytes())
        .map_err(|e| format!("Failed to write file: {e}"))?;
    file.flush()
        .map_err(|e| format!("Failed to write file: {e}"))?;
    Ok(())
}

pub fn read_file(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    if path_is_blocked(p) {
        return Err(format!("Access to sensitive path '{path}' is blocked by policy"));
    }
    if !p.exists() {
        return Err(format!("File '{path}' does not exist"));
    }
    let resolved = resolve_path(path)?;
    if path_is_blocked(&resolved) {
        return Err(format!("Access to sensitive path '{path}' is blocked by policy"));
    }
    let len = fs::metadata(&resolved)
        .map(|m| m.len())
        .map_err(|e| format!("Failed to stat file: {e}"))?;
    if len > MAX_FILE_BYTES {
        return Err(format!(
            "File '{path}' is {len} bytes, exceeding the {MAX_FILE_BYTES}-byte read cap; narrow the request (e.g. read a specific log section)"
        ));
    }
    read_verified(&resolved)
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
    if path_is_blocked(p) {
        return Err(format!(
            "Write to sensitive path '{path}' is blocked by policy"
        ));
    }
    // Resolve first (see `resolve_path`) so the write targets the same
    // object the policy check inspected.
    let resolved = resolve_path(path)?;
    if path_is_blocked(&resolved) {
        return Err(format!(
            "Write to sensitive path '{path}' is blocked by policy"
        ));
    }
    write_verified(&resolved, content)
        .map(|_| format!("Successfully wrote {} bytes to {path}", content.len()))
}

/// Maximum number of directory entries retained in memory for one listing.
/// A directory with millions of entries must not allocate an unbounded
/// vector (the tool only ever displays a short preview).
pub const MAX_DIRECTORY_ENTRIES: usize = 2_000;

/// Maximum number of directory entries *scanned* for one listing. Beyond
/// this the scan stops; the reported total is then a lower bound.
const MAX_DIRECTORY_SCAN: usize = 50_000;

/// Result of a directory listing: the retained entries plus the number of
/// entries actually seen (which may exceed the retained slice).
pub struct DirectoryListing {
    pub entries: Vec<FileEntry>,
    /// Number of entries observed; equal to `entries.len()` unless the scan
    /// hit `MAX_DIRECTORY_SCAN`.
    pub total: usize,
    /// True when the scan stopped early because of the scan cap.
    pub truncated: bool,
}

pub fn list_directory(path: Option<&str>) -> Result<DirectoryListing, String> {
    let root = path
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    let read = fs::read_dir(&root).map_err(|e| format!("Failed to list directory: {e}"))?;
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut truncated = false;

    for entry in read.flatten() {
        total += 1;
        if total > MAX_DIRECTORY_SCAN {
            truncated = true;
            break;
        }
        if out.len() >= MAX_DIRECTORY_ENTRIES {
            continue;
        }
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
    Ok(DirectoryListing {
        entries: out,
        total,
        truncated,
    })
}

/// Maximum number of directories visited by one recursive search.
const MAX_SEARCH_DIRS: usize = 20_000;

pub fn search_files(pattern: &str, root: Option<&str>) -> Result<Vec<FileEntry>, String> {
    let base = root
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    // Canonicalize the search root so symlinks/junctions inside the tree
    // cannot silently redirect the walk outside of it.
    let canonical_root = fs::canonicalize(&base).unwrap_or_else(|_| base.clone());

    let pattern_lower = pattern.to_lowercase();
    let mut results = Vec::new();
    let mut visited = 0usize;
    walk_dir(
        &base,
        &canonical_root,
        &pattern_lower,
        &mut results,
        0,
        100,
        &mut visited,
    );
    Ok(results)
}

#[allow(clippy::too_many_arguments)]
fn walk_dir(
    dir: &Path,
    canonical_root: &Path,
    pattern: &str,
    out: &mut Vec<FileEntry>,
    depth: usize,
    max_results: usize,
    visited: &mut usize,
) {
    if depth > 8 || out.len() >= max_results || *visited >= MAX_SEARCH_DIRS {
        return;
    }
    *visited += 1;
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
                // Containment: a symlink or Windows junction inside the tree
                // must not redirect the walk to another location on disk.
                let stays_inside = fs::canonicalize(&path)
                    .map(|real| real.starts_with(canonical_root))
                    .unwrap_or(false);
                if stays_inside {
                    walk_dir(
                        &path,
                        canonical_root,
                        pattern,
                        out,
                        depth + 1,
                        max_results,
                        visited,
                    );
                }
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

    #[test]
    fn sensitive_path_policy_blocks_credential_aliases() {
        // Exact protected names.
        assert!(path_is_blocked(Path::new("C:/Dex/bridge.token")));
        assert!(path_is_blocked(Path::new("C:/Dex/bridge.goal.token")));
        assert!(path_is_blocked(Path::new("C:/Dex/bridge.read.token")));
        assert!(path_is_blocked(Path::new("C:/Dex/dex.db")));
        assert!(path_is_blocked(Path::new("C:/home/u/.ssh/id_rsa")));
        assert!(path_is_blocked(Path::new("C:/home/u/server.pem")));
        assert!(path_is_blocked(Path::new("C:/home/u/server.key")));

        // Windows normalizes trailing dots/spaces away, so those aliases
        // address the very same protected file.
        assert!(path_is_blocked(Path::new("C:/Dex/bridge.token.")));
        assert!(path_is_blocked(Path::new("C:/Dex/bridge.token ")));

        // Alternate data streams open the default stream of a protected
        // file and must be refused.
        assert!(path_is_blocked(Path::new("C:/Dex/bridge.token::$DATA")));
        assert!(path_is_blocked(Path::new("C:/Dex/bridge.token:stream")));

        // Env files and browser secret stores are credential files too.
        assert!(path_is_blocked(Path::new("C:/Dex/.env")));
        assert!(path_is_blocked(Path::new("C:/Dex/.env.local")));
        assert!(path_is_blocked(Path::new("C:/Dex/production.env")));
        assert!(path_is_blocked(Path::new("C:/Users/u/AppData/Local/Google/Chrome/User Data/Default/Local State")));
        assert!(path_is_blocked(Path::new("C:/Dex/oauth.token")));

        // Ordinary paths stay usable, including env templates.
        assert!(!path_is_blocked(Path::new("C:/Dex/src/main.rs")));
        assert!(!path_is_blocked(Path::new("C:/Dex/notes.txt")));
        assert!(!path_is_blocked(Path::new("C:/Dex/.env.example")));
    }

    #[test]
    fn directory_listing_and_search_are_bounded() {
        let dir = std::env::temp_dir().join(format!("dex_files_list_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("nested")).unwrap();
        for i in 0..25 {
            std::fs::write(dir.join(format!("file_{i}.txt")), "x").unwrap();
        }
        std::fs::write(dir.join("nested").join("deep_match.txt"), "x").unwrap();

        let listing = list_directory(Some(&dir.to_string_lossy())).expect("listing must succeed");
        assert_eq!(listing.total, 26, "every entry is counted");
        assert!(listing.entries.len() <= MAX_DIRECTORY_ENTRIES);
        assert!(!listing.truncated);

        // The recursive search finds the nested match but never leaves the
        // root (the walk is containment-checked).
        let results = search_files("deep_match", Some(&dir.to_string_lossy())).expect("search must succeed");
        assert_eq!(results.len(), 1);
        assert!(results[0].path.contains("deep_match.txt"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_write_uses_the_resolved_path() {
        let dir = std::env::temp_dir().join(format!("dex_files_resolve_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("resolved.txt");
        std::fs::write(&target, "old").unwrap();

        write_file(&target.to_string_lossy(), "new").expect("write must succeed");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");

        // A relative ".." path that escapes the directory is still written
        // (the caller is trusted to the workspace policy), but it must not
        // silently target the protected token file.
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_path_refuses_ungrounded_parent_traversal() {
        let err = resolve_path("../../nonexistent_dex_dir_xyz/file.txt")
            .expect_err("leading .. without a grounded ancestor must be refused");
        assert!(err.contains("Refusing to resolve path"), "unexpected error: {err}");
    }
}
