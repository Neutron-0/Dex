//! Persistent local long-term memory bank stored in `%APPDATA%/dex-pet/memory.json`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAX_MEMORIES: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryItem {
    pub value: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryStore {
    pub entries: HashMap<String, MemoryItem>,
}

fn memory_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("dex-pet").join("memory.json")
}

fn global_store() -> &'static Mutex<MemoryStore> {
    static STORE: OnceLock<Mutex<MemoryStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        let store = load_from_disk();
        Mutex::new(store)
    })
}

fn load_from_disk() -> MemoryStore {
    let path = memory_path();
    if let Ok(data) = fs::read_to_string(&path) {
        if let Ok(store) = serde_json::from_str::<MemoryStore>(&data) {
            return store;
        }
    }
    MemoryStore::default()
}

fn save_to_disk(store: &MemoryStore) -> Result<(), String> {
    let path = memory_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let data = serde_json::to_string_pretty(store)
        .map_err(|e| format!("Serialization error: {e}"))?;
    fs::write(&path, data).map_err(|e| format!("Save error: {e}"))
}

/// Store a key-value memory item into long-term memory.
pub fn remember(key: &str, value: &str) -> Result<String, String> {
    let k = key.trim().to_lowercase();
    let v = value.trim();
    if k.is_empty() || v.is_empty() {
        return Err("Memory key and value cannot be empty".to_string());
    }

    let mut lock = global_store().lock().unwrap();
    if lock.entries.len() >= MAX_MEMORIES && !lock.entries.contains_key(&k) {
        // Evict oldest if limit reached
        if let Some(oldest_key) = lock.entries.keys().next().cloned() {
            lock.entries.remove(&oldest_key);
        }
    }

    let date_str = crate::system::date_now();
    lock.entries.insert(
        k.clone(),
        MemoryItem {
            value: v.to_string(),
            updated_at: date_str,
        },
    );

    let _ = save_to_disk(&lock);
    Ok(format!("Remembered: '{k}' = '{v}'"))
}

/// Recall a stored memory by key.
pub fn recall(key: &str) -> Option<String> {
    let k = key.trim().to_lowercase();
    let lock = global_store().lock().unwrap();
    lock.entries.get(&k).map(|item| item.value.clone())
}

/// Delete a stored memory by key.
pub fn forget(key: &str) -> Result<String, String> {
    let k = key.trim().to_lowercase();
    let mut lock = global_store().lock().unwrap();
    if lock.entries.remove(&k).is_some() {
        let _ = save_to_disk(&lock);
        Ok(format!("Removed '{k}' from memory."))
    } else {
        Err(format!("No memory found for '{k}'"))
    }
}

/// List all stored key-value memories.
pub fn list_memories() -> Vec<(String, String)> {
    let lock = global_store().lock().unwrap();
    let mut list: Vec<(String, String)> = lock
        .entries
        .iter()
        .map(|(k, v)| (k.clone(), v.value.clone()))
        .collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    list
}

/// Search memories containing a query string.
pub fn search_memories(query: &str) -> Vec<(String, String)> {
    let q = query.trim().to_lowercase();
    let lock = global_store().lock().unwrap();
    lock.entries
        .iter()
        .filter(|(k, v)| k.contains(&q) || v.value.to_lowercase().contains(&q))
        .map(|(k, v)| (k.clone(), v.value.clone()))
        .collect()
}

/// Format memories into a concise prompt block for LLM system context.
pub fn format_for_prompt() -> String {
    let list = list_memories();
    if list.is_empty() {
        return String::new();
    }
    let items: Vec<String> = list.into_iter().map(|(k, v)| format!("- {k}: {v}")).collect();
    format!("\n\n[Persistent Memory Bank]\n{}", items.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_remember_recall_forget_cycle() {
        let test_key = "dex_test_fav_color";
        let test_val = "purple";
        assert!(remember(test_key, test_val).is_ok());
        assert_eq!(recall(test_key), Some("purple".to_string()));
        assert!(forget(test_key).is_ok());
        assert_eq!(recall(test_key), None);
    }
}
