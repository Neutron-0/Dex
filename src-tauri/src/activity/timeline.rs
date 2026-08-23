//! Bounded Activity Timeline Store
//!
//! Maintains chronological activity history with bounded in-memory capacity,
//! optional local persistence, and snapshot recovery for UI reconnects.

use super::types::ActivityItem;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

pub struct TimelineStore {
    max_capacity: usize,
    items: RwLock<VecDeque<ActivityItem>>,
    storage_path: Option<PathBuf>,
}

impl TimelineStore {
    pub fn new(max_capacity: usize) -> Self {
        let storage_path = dirs::config_dir().map(|p| p.join("Dex").join("timeline.json"));

        let initial_items = if let Some(ref path) = storage_path {
            if path.exists() {
                fs::read_to_string(path)
                    .ok()
                    .and_then(|json| serde_json::from_str::<Vec<ActivityItem>>(&json).ok())
                    .map(VecDeque::from)
                    .unwrap_or_else(VecDeque::new)
            } else {
                VecDeque::new()
            }
        } else {
            VecDeque::new()
        };

        Self {
            max_capacity,
            items: RwLock::new(initial_items),
            storage_path,
        }
    }

    /// Record a new ActivityItem into the timeline.
    /// Evicts oldest items if capacity is exceeded.
    pub fn record(&self, item: ActivityItem) {
        let mut guard = match self.items.write() {
            Ok(g) => g,
            Err(_) => return, // Poison recovery
        };

        // Add to front (newest first)
        guard.push_front(item);

        // Enforce upper bound
        while guard.len() > self.max_capacity {
            guard.pop_back();
        }

        // Trigger asynchronous/eventual save
        self.save_snapshot_locked(&guard);
    }

    /// Get snapshot of recent activities (newest first).
    pub fn get_snapshot(&self, limit: usize) -> Vec<ActivityItem> {
        let guard = match self.items.read() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        guard.iter().take(limit).cloned().collect()
    }

    /// Clear all timeline entries
    pub fn clear(&self) {
        if let Ok(mut guard) = self.items.write() {
            guard.clear();
            self.save_snapshot_locked(&guard);
        }
    }

    fn save_snapshot_locked(&self, items: &VecDeque<ActivityItem>) {
        if let Some(ref path) = self.storage_path {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let list: Vec<ActivityItem> = items.iter().take(100).cloned().collect();
            if let Ok(json) = serde_json::to_string(&list) {
                let _ = fs::write(path, json);
            }
        }
    }
}

impl Default for TimelineStore {
    fn default() -> Self {
        Self::new(500)
    }
}
