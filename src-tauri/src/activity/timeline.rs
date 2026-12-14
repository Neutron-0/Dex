//! Bounded Activity Timeline Store
//!
//! Maintains chronological activity history with bounded in-memory capacity,
//! optional local persistence, and snapshot recovery for UI reconnects.

use super::types::ActivityItem;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::RwLock;

pub struct TimelineStore {
    max_capacity: usize,
    items: RwLock<VecDeque<ActivityItem>>,
    storage_path: Option<PathBuf>,
    last_saved_ms: AtomicU64,
    pending_count: AtomicUsize,
}

impl TimelineStore {
    pub fn new(max_capacity: usize) -> Self {
        let storage_path = dirs::config_dir().map(|p| p.join("Dex").join("timeline.json"));

        let mut initial_items = if let Some(ref path) = storage_path {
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
        // Enforce capacity on load too (oversized/corrupt snapshot file).
        initial_items.truncate(max_capacity);

        Self {
            max_capacity,
            items: RwLock::new(initial_items),
            storage_path,
            last_saved_ms: AtomicU64::new(0),
            pending_count: AtomicUsize::new(0),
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

        // Debounce disk writes to at most once every 5 seconds or 20 events to avoid disk thrashing
        let now = chrono::Utc::now().timestamp_millis() as u64;
        let last = self.last_saved_ms.load(Ordering::Relaxed);
        let count = self.pending_count.fetch_add(1, Ordering::Relaxed) + 1;

        if now.saturating_sub(last) >= 5000 || count >= 20 {
            self.last_saved_ms.store(now, Ordering::Relaxed);
            self.pending_count.store(0, Ordering::Relaxed);
            self.save_snapshot_locked(&guard);
        }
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
            self.pending_count.store(0, Ordering::Relaxed);
            self.last_saved_ms.store(0, Ordering::Relaxed);
            self.save_snapshot_locked(&guard);
        }
    }

    /// Persist the current snapshot right away.
    ///
    /// Writes are debounced (at most once every 5 s), so a shutdown would
    /// otherwise drop the last few entries: the in-memory timeline dies with
    /// the process while the file on disk stays stale.
    pub fn flush(&self) {
        if let Ok(guard) = self.items.read() {
            let now = chrono::Utc::now().timestamp_millis() as u64;
            self.last_saved_ms.store(now, Ordering::Relaxed);
            self.pending_count.store(0, Ordering::Relaxed);
            self.save_snapshot_locked(&guard);
        }
    }

    fn save_snapshot_locked(&self, items: &VecDeque<ActivityItem>) {
        if let Some(ref path) = self.storage_path {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let list: Vec<ActivityItem> = items.iter().take(self.max_capacity).cloned().collect();
            if let Ok(json) = serde_json::to_string(&list) {
                if let Err(e) = fs::write(path, json) {
                    // Never swallow this: a silently dropped snapshot means
                    // the timeline is empty again after a restart.
                    log::warn!(target: "activity", "failed to persist the timeline snapshot: {e}");
                }
            }
        }
    }
}

impl Default for TimelineStore {
    fn default() -> Self {
        Self::new(500)
    }
}
