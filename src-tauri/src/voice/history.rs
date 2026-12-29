//! Searchable Local Dictation History
//!
//! Stores dictation results locally (`%APPDATA%/Dex/dictation_history.json`)
//! with 7-day default retention, bounded entry count, delete-all, and an off
//! switch. No audio is retained by default.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MAX_HISTORY_ENTRIES: usize = 2000;
const MS_PER_DAY: u64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRetention {
    Off,
    Day,
    #[default]
    Week,
    Month,
    Forever,
}

impl HistoryRetention {
    pub fn from_str_lenient(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "off" | "0" => Self::Off,
            "day" | "1" | "24h" => Self::Day,
            "month" | "30" => Self::Month,
            "forever" => Self::Forever,
            _ => Self::Week,
        }
    }

    pub fn max_age_ms(self) -> Option<u64> {
        match self {
            Self::Off | Self::Forever => None,
            Self::Day => Some(MS_PER_DAY),
            Self::Week => Some(7 * MS_PER_DAY),
            Self::Month => Some(30 * MS_PER_DAY),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictationHistoryEntry {
    pub id: String,
    pub timestamp_ms: u64,
    /// Raw ASR transcript before any cleanup (retained so cleanup can be undone).
    pub raw_text: String,
    /// Layer 1 deterministic output.
    pub layer1_text: String,
    /// Layer 2 local cleanup output.
    pub layer2_text: String,
    /// Final text (after optional Layer 3 Polish).
    pub final_text: String,
    pub app_process: Option<String>,
    pub model: String,
    pub backend: String,
    pub release_to_paste_ms: u64,
    pub polish_used: bool,
    pub pasted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct DictationHistoryFile {
    pub retention: HistoryRetention,
    pub entries: Vec<DictationHistoryEntry>,
}

#[derive(Clone)]
pub struct DictationHistory {
    path: PathBuf,
    state: Arc<Mutex<DictationHistoryFile>>,
}

impl Default for DictationHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl DictationHistory {
    pub fn new() -> Self {
        let base_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Dex");
        let _ = fs::create_dir_all(&base_dir);
        Self::with_path(base_dir.join("dictation_history.json"))
    }

    pub fn with_path(path: PathBuf) -> Self {
        let mut data = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<DictationHistoryFile>(&s).ok())
            .unwrap_or_default();
        prune_entries(&mut data.entries, data.retention, now_ms());
        Self {
            path,
            state: Arc::new(Mutex::new(data)),
        }
    }

    pub fn set_retention(&self, retention: HistoryRetention) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|e| e.to_string())?;
        guard.retention = retention;
        prune_entries(&mut guard.entries, retention, now_ms());
        self.save_locked(&guard)
    }

    pub fn get_retention(&self) -> HistoryRetention {
        self.state
            .lock()
            .map(|g| g.retention)
            .unwrap_or(HistoryRetention::Week)
    }

    pub fn record(&self, entry: DictationHistoryEntry) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|e| e.to_string())?;
        if guard.retention == HistoryRetention::Off {
            return Ok(());
        }
        guard.entries.insert(0, entry);
        let retention = guard.retention;
        prune_entries(&mut guard.entries, retention, now_ms());
        self.save_locked(&guard)
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<DictationHistoryEntry> {
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        let retention = guard.retention;
        prune_entries(&mut guard.entries, retention, now_ms());
        let q = query.trim().to_lowercase();
        guard
            .entries
            .iter()
            .filter(|e| {
                if q.is_empty() {
                    return true;
                }
                e.final_text.to_lowercase().contains(&q)
                    || e.raw_text.to_lowercase().contains(&q)
                    || e.app_process
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            })
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    pub fn latest(&self) -> Option<DictationHistoryEntry> {
        let guard = self.state.lock().ok()?;
        guard.entries.first().cloned()
    }

    pub fn clear(&self) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|e| e.to_string())?;
        guard.entries.clear();
        self.save_locked(&guard)
    }

    fn save_locked(&self, data: &DictationHistoryFile) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        if self.path.exists() {
            let _ = fs::remove_file(&self.path);
        }
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }
}

fn prune_entries(
    entries: &mut Vec<DictationHistoryEntry>,
    retention: HistoryRetention,
    now: u64,
) {
    if let Some(max_age) = retention.max_age_ms() {
        let cutoff = now.saturating_sub(max_age);
        entries.retain(|e| e.timestamp_ms >= cutoff);
    }
    if entries.len() > MAX_HISTORY_ENTRIES {
        entries.truncate(MAX_HISTORY_ENTRIES);
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
