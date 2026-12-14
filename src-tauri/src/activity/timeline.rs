//! Bounded Activity Timeline Store
//!
//! Maintains chronological activity history with bounded in-memory capacity,
//! optional local persistence, and snapshot recovery for UI reconnects.

use super::types::ActivityItem;
use std::collections::VecDeque;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::RwLock;

/// Hard cap on the persisted snapshot read at startup: a corrupt or
/// runaway timeline.json must not be fully materialized into memory.
const MAX_TIMELINE_FILE_BYTES: u64 = 8 * 1024 * 1024;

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
                match fs::metadata(path) {
                    Ok(meta) if meta.len() > MAX_TIMELINE_FILE_BYTES => {
                        log::warn!(
                            target: "activity",
                            "timeline file {} is {} bytes (cap {MAX_TIMELINE_FILE_BYTES}); starting empty",
                            path.display(),
                            meta.len()
                        );
                        VecDeque::new()
                    }
                    _ => fs::read_to_string(path)
                        .ok()
                        .and_then(|json| serde_json::from_str::<Vec<ActivityItem>>(&json).ok())
                        .map(VecDeque::from)
                        .unwrap_or_else(VecDeque::new),
                }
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
    pub fn record(&self, mut item: ActivityItem) {
        // Defense-in-depth size caps: direct bus publishers bypass the
        // normalizer, and 500 items with unbounded strings would blow up
        // memory and the persisted file.
        if item.title.chars().count() > 200 {
            item.title = crate::utils::truncate_str(&item.title, 200).to_string();
        }
        if item.summary.chars().count() > 2000 {
            item.summary = crate::utils::truncate_str(&item.summary, 2000).to_string();
        }
        if item.id.chars().count() > 128 {
            item.id = crate::utils::truncate_str(&item.id, 128).to_string();
        }

        let mut guard = self.items.write().unwrap_or_else(|e| e.into_inner());

        // Add to front (newest first)
        guard.push_front(item);

        // Enforce upper bound
        while guard.len() > self.max_capacity {
            guard.pop_back();
        }

        // Debounce disk writes to at most once every 5 seconds or 20 events to avoid disk thrashing.
        // Counters reset ONLY after a successful write, so a failed save
        // retries on the next event instead of silently dropping the batch.
        let now = chrono::Utc::now().timestamp_millis() as u64;
        let last = self.last_saved_ms.load(Ordering::Relaxed);
        let count = self.pending_count.fetch_add(1, Ordering::Relaxed) + 1;

        if now.saturating_sub(last) >= 5000 || count >= 20 {
            match self.save_snapshot_locked(&guard) {
                Ok(()) => {
                    self.last_saved_ms.store(now, Ordering::Relaxed);
                    self.pending_count.store(0, Ordering::Relaxed);
                }
                Err(e) => {
                    log::warn!(target: "activity", "timeline snapshot save failed (will retry on next event): {e}");
                }
            }
        }
    }

    /// Get snapshot of recent activities (newest first).
    pub fn get_snapshot(&self, limit: usize) -> Vec<ActivityItem> {
        let guard = self.items.read().unwrap_or_else(|e| e.into_inner());
        guard.iter().take(limit).cloned().collect()
    }

    /// Clear all timeline entries and persist the empty state.
    pub fn clear(&self) -> Result<(), String> {
        let mut guard = self.items.write().unwrap_or_else(|e| e.into_inner());
        guard.clear();
        self.save_snapshot_locked(&guard)?;
        self.pending_count.store(0, Ordering::Relaxed);
        self.last_saved_ms.store(0, Ordering::Relaxed);
        Ok(())
    }

    /// Persist the current snapshot right away.
    ///
    /// Writes are debounced (at most once every 5 s), so a shutdown would
    /// otherwise drop the last few entries: the in-memory timeline dies with
    /// the process while the file on disk stays stale.
    pub fn flush(&self) -> Result<(), String> {
        let guard = self.items.read().unwrap_or_else(|e| e.into_inner());
        let result = self.save_snapshot_locked(&guard);
        if result.is_ok() {
            let now = chrono::Utc::now().timestamp_millis() as u64;
            self.last_saved_ms.store(now, Ordering::Relaxed);
            self.pending_count.store(0, Ordering::Relaxed);
        }
        result
    }

    /// Atomically persist the snapshot (temp file in the same directory +
    /// rename): a crash mid-write truncates the live file in place and the
    /// next load would lose the whole timeline.
    fn save_snapshot_locked(&self, items: &VecDeque<ActivityItem>) -> Result<(), String> {
        if let Some(ref path) = self.storage_path {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create timeline directory: {e}"))?;
            }
            let list: Vec<ActivityItem> = items.iter().take(self.max_capacity).cloned().collect();
            let json = serde_json::to_string(&list)
                .map_err(|e| format!("Failed to serialize timeline snapshot: {e}"))?;
            let tmp_path = path.with_extension("json.tmp");
            {
                let mut f = fs::File::create(&tmp_path)
                    .map_err(|e| format!("Failed to persist timeline snapshot: {e}"))?;
                f.write_all(json.as_bytes())
                    .and_then(|_| f.sync_all())
                    .map_err(|e| format!("Failed to persist timeline snapshot: {e}"))?;
            }
            fs::rename(&tmp_path, path)
                .map_err(|e| format!("Failed to persist timeline snapshot: {e}"))?;
        }
        Ok(())
    }
}

impl Default for TimelineStore {
    fn default() -> Self {
        Self::new(500)
    }
}
