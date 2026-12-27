//! Tauri IPC Command Handlers for semantic long-term memory.
//!
//! MemoryView previously "saved" and "deleted" memories by starting a
//! natural-language execution (`remember key '...'`), which the offline
//! planner turned into a system-stats step — nothing was persisted and
//! the UI showed hardcoded seed entries. These commands talk to the
//! native memory store directly (which enforces the size caps).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct MemoryEntry {
    pub key: String,
    pub value: String,
}

/// Upper bound on entries returned to the UI in one call.
const MAX_LISTED_MEMORIES: usize = 1000;

#[tauri::command]
pub async fn get_memories() -> Result<Vec<MemoryEntry>, String> {
    let mut entries: Vec<MemoryEntry> = crate::native::memory::list_memories()
        .into_iter()
        .map(|(key, value)| MemoryEntry { key, value })
        .collect();
    entries.truncate(MAX_LISTED_MEMORIES);
    Ok(entries)
}

#[tauri::command]
pub async fn remember_memory(key: String, value: String) -> Result<(), String> {
    let lower_key = key.to_lowercase();
    if ["api_key", "apikey", "password", "secret", "token", "private_key"]
        .iter()
        .any(|k| lower_key.contains(k))
        || crate::privacy::SecretRedactor::redact(&value) != value
    {
        return Err("Refusing to store secret or credential material in long-term memory.".to_string());
    }
    crate::native::memory::remember(&key, &value).map(|_| ())
}

#[tauri::command]
pub async fn forget_memory(key: String) -> Result<(), String> {
    crate::native::memory::forget(&key).map(|_| ())
}

#[tauri::command]
pub async fn clear_memories() -> Result<usize, String> {
    let entries = crate::native::memory::list_memories();
    let count = entries.len();
    for (key, _) in entries {
        crate::native::memory::forget(&key)?;
    }
    Ok(count)
}
