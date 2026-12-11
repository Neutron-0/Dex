//! Activity Deduplicator & Milestone Filter
//!
//! Suppresses rapid identical events within a sliding time window and aggregates occurrence counts.

use super::types::ActivityItem;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct DeduplicationEntry {
    last_seen: Instant,
    occurrences: u32,
    item: ActivityItem,
}

pub struct ActivityDeduplicator {
    window: Duration,
    entries: Mutex<HashMap<String, DeduplicationEntry>>,
}

impl ActivityDeduplicator {
    pub fn new(window_ms: u64) -> Self {
        Self {
            window: Duration::from_millis(window_ms),
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Process an activity through the deduplicator.
    /// Returns Some(ActivityItem) if this event should be forwarded to the ActivityBus.
    /// If it is a duplicate within the window, increments occurrence count and returns None.
    pub fn process(&self, mut item: ActivityItem) -> Option<ActivityItem> {
        let key = format!("{}:{}:{}", item.title, item.summary, item.severity as u8);
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();

        // Evict expired entries older than 3x window
        let max_age = self.window * 3;
        guard.retain(|_, entry| now.duration_since(entry.last_seen) < max_age);

        if let Some(entry) = guard.get_mut(&key) {
            if now.duration_since(entry.last_seen) < self.window {
                entry.occurrences += 1;
                // Fixed window: do NOT refresh last_seen on duplicates,
                // otherwise a steady stream of repeats suppresses forever
                // and never ages out.
                return None;
            } else {
                // New distinct burst after window expired
                entry.occurrences = 1;
                entry.last_seen = now;
                entry.item = item.clone();
                return Some(item);
            }
        }

        // First occurrence
        guard.insert(
            key,
            DeduplicationEntry {
                last_seen: now,
                occurrences: 1,
                item: item.clone(),
            },
        );

        item.occurrences = 1;
        Some(item)
    }

    /// Get aggregated count for a given item key
    pub fn get_occurrence_count(&self, title: &str, summary: &str) -> u32 {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        for entry in guard.values() {
            if entry.item.title == title && entry.item.summary == summary {
                return entry.occurrences;
            }
        }
        1
    }
}

impl Default for ActivityDeduplicator {
    fn default() -> Self {
        Self::new(3000) // 3 second default window
    }
}
