//! Persistent Key-Value Semantic Memory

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
    let _guard = MEMORY_LOCK.lock().unwrap();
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
    let _guard = MEMORY_LOCK.lock().unwrap();
    let path = get_memory_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn remember(key: &str, value: &str) -> Result<String, String> {
    let mut map = load_memories();
    map.insert(key.to_string(), value.to_string());
    save_memories(&map)?;
    Ok(format!("Saved memory '{key}'"))
}

pub fn recall(key: &str) -> Option<String> {
    let map = load_memories();
    map.get(key).cloned()
}

pub fn forget(key: &str) -> Result<String, String> {
    let mut map = load_memories();
    if map.remove(key).is_some() {
        save_memories(&map)?;
        Ok(format!("Removed memory '{key}'"))
    } else {
        Err(format!("No memory found for '{key}'"))
    }
}

pub fn list_memories() -> Vec<(String, String)> {
    let map = load_memories();
    map.into_iter().collect()
}
