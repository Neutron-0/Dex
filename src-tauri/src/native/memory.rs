//! Persistent Key-Value Semantic Memory with SQLite & JSON File Mirroring

use crate::storage::Database;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static MEMORY_LOCK: Mutex<()> = Mutex::new(());

fn get_memory_file_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("dex-pet")
        .join("memory.json")
}

pub fn load_memories() -> HashMap<String, String> {
    let _guard = MEMORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    load_memories_locked()
}

/// Load assuming MEMORY_LOCK is already held by the caller. Splitting the
/// lock/load/save cycle this way lets remember/forget hold one lock across
/// the whole read-modify-write instead of losing updates between the
/// load-lock release and the save-lock acquisition.
fn load_memories_locked() -> HashMap<String, String> {

    // First try SQLite database
    if let Some(db) = Database::shared() {
        let db_mems = db.list_memories();
        if !db_mems.is_empty() {
            return db_mems.into_iter().collect();
        }
    }

    // Fall back to legacy json file
    let path = get_memory_file_path();
    if !path.exists() {
        return HashMap::new();
    }
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_memories(map: &HashMap<String, String>) -> Result<(), String> {
    let _guard = MEMORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    save_memories_locked(map)
}

/// Save assuming MEMORY_LOCK is already held (see load_memories_locked).
fn save_memories_locked(map: &HashMap<String, String>) -> Result<(), String> {

    // Write to SQLite. A failed write must be reported: the SQLite store
    // is authoritative when it holds rows, so a swallowed error would
    // make a "saved" memory invisible to every later read.
    if let Some(db) = Database::shared() {
        for (k, v) in map {
            db.set_memory(k, v)
                .map_err(|e| format!("Failed to persist memory '{k}': {e}"))?;
        }
    }

    // Mirror to JSON file
    let path = get_memory_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn remember(key: &str, value: &str) -> Result<String, String> {
    // Bound stored facts: keys/values come from model output and spoken
    // dictation; unbounded values bloat the DB/file and every later
    // list_memories payload.
    const MAX_KEY_CHARS: usize = 256;
    const MAX_VALUE_CHARS: usize = 10_000;
    if key.trim().is_empty() {
        return Err("Memory key must not be empty".to_string());
    }
    if key.chars().count() > MAX_KEY_CHARS {
        return Err(format!("Memory key too long (max {MAX_KEY_CHARS} chars)"));
    }
    if value.chars().count() > MAX_VALUE_CHARS {
        return Err(format!(
            "Memory value too long ({} chars, max {MAX_VALUE_CHARS})",
            value.chars().count()
        ));
    }
    // Hold the lock across load→mutate→save: releasing it between the
    // load and the save let concurrent remember/forget calls lost-update.
    let _guard = MEMORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = load_memories_locked();
    const MAX_MEMORIES: usize = 1000;
    if !map.contains_key(key) && map.len() >= MAX_MEMORIES {
        return Err(format!(
            "Memory store is full (max {MAX_MEMORIES} entries); forget something first"
        ));
    }
    map.insert(key.to_string(), value.to_string());
    // save_memories persists to SQLite (authoritative) and mirrors to the
    // JSON file; a failed write is reported instead of being swallowed.
    save_memories_locked(&map)?;
    Ok(format!("Saved memory '{key}'"))
}

pub fn recall(key: &str) -> Option<String> {
    if let Some(db) = Database::shared() {
        if let Some(val) = db.get_memory(key) {
            return Some(val);
        }
    }
    let map = load_memories();
    map.get(key).cloned()
}

pub fn forget(key: &str) -> Result<String, String> {
    let _guard = MEMORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = load_memories_locked();
    // The key may live in the SQLite store only (the JSON mirror can lag
    // behind), so the database deletion decides whether it existed.
    let deleted_in_db = match Database::shared() {
        Some(db) => db.delete_memory(key)?,
        None => false,
    };
    let existed_in_file = map.remove(key).is_some();
    if !deleted_in_db && !existed_in_file {
        return Err(format!("No memory found for '{key}'"));
    }
    // Rewrite the mirror without the removed key.
    save_memories_locked(&map)?;
    Ok(format!("Removed memory '{key}'"))
}

pub fn list_memories() -> Vec<(String, String)> {
    if let Some(db) = Database::shared() {
        let list = db.list_memories();
        if !list.is_empty() {
            return list;
        }
    }
    let map = load_memories();
    map.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remember_rejects_oversize_and_empty_inputs_before_storing() {
        // Validation happens before any DB/file write, so these are
        // side-effect free.
        assert!(remember("", "v").is_err(), "empty key");
        assert!(remember("   ", "v").is_err(), "blank key");
        assert!(remember(&"k".repeat(257), "v").is_err(), "key over 256 chars");
        assert!(
            remember("fine-key", &"v".repeat(10_001)).is_err(),
            "value over 10k chars"
        );
    }
}
