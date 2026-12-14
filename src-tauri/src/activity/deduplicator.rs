//! Activity Deduplicator & Milestone Filter
//!
//! Suppresses rapid identical events within a sliding time window and aggregates occurrence counts.

use super::types::ActivityItem;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct DeduplicationEntry {
    last_seen: Instant,
    /// Occurrences in the CURRENT burst (drives suppression).
    occurrences: u32,
    /// Cumulative occurrences across all bursts (reported on forwarded items).
    total_occurrences: u32,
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
    /// Forwarded items carry the CUMULATIVE occurrence total, so suppressed
    /// repeats stay visible in the count instead of resetting to 1 unseen.
    pub fn process(&self, mut item: ActivityItem) -> Option<ActivityItem> {
        // Unit-separator key fields: a colon join collides across field
        // boundaries (title "a:b" + summary "c" vs title "a" + summary "b:c").
        let key = format!(
            "{}\u{1f}{}\u{1f}{}",
            item.title, item.summary, item.severity as u8
        );
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();

        // Evict expired entries older than 3x window
        let max_age = self.window * 3;
        guard.retain(|_, entry| now.duration_since(entry.last_seen) < max_age);

        if let Some(entry) = guard.get_mut(&key) {
            if now.duration_since(entry.last_seen) < self.window {
                entry.occurrences += 1;
                entry.total_occurrences += 1;
                entry.item.occurrences = entry.total_occurrences;
                // Fixed window: do NOT refresh last_seen on duplicates,
                // otherwise a steady stream of repeats suppresses forever
                // and never ages out.
                return None;
            } else {
                // New burst after the window: cumulative total carries over.
                entry.occurrences = 1;
                entry.total_occurrences += 1;
                entry.last_seen = now;
                entry.item = item.clone();
                entry.item.occurrences = entry.total_occurrences;
                item.occurrences = entry.total_occurrences;
                return Some(item);
            }
        }

        // Bound retained entries even under a distinct-title burst faster
        // than expiry eviction: drop the least-recently-seen entry.
        const MAX_DEDUP_ENTRIES: usize = 512;
        if guard.len() >= MAX_DEDUP_ENTRIES {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, e)| e.last_seen)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }

        // First occurrence
        guard.insert(
            key,
            DeduplicationEntry {
                last_seen: now,
                occurrences: 1,
                total_occurrences: 1,
                item: item.clone(),
            },
        );

        item.occurrences = 1;
        Some(item)
    }

    /// Get aggregated (cumulative) count for a given item key; 0 when absent.
    pub fn get_occurrence_count(&self, title: &str, summary: &str) -> u32 {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        for entry in guard.values() {
            if entry.item.title == title && entry.item.summary == summary {
                return entry.total_occurrences;
            }
        }
        0
    }
}

impl Default for ActivityDeduplicator {
    fn default() -> Self {
        Self::new(3000) // 3 second default window
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::types::{ActivitySeverity, ActivitySource, ActivityStatus};

    fn item(title: &str, summary: &str) -> ActivityItem {
        ActivityItem {
            id: "x".to_string(),
            timestamp_ms: 0,
            source: ActivitySource::System,
            title: title.to_string(),
            summary: summary.to_string(),
            severity: ActivitySeverity::Info,
            status: ActivityStatus::Started,
            correlation: Default::default(),
            occurrences: 99, // caller-set garbage must be normalized
        }
    }

    #[test]
    fn cumulative_occurrences_survive_bursts() {
        let dedup = ActivityDeduplicator::new(60_000);
        let first = dedup.process(item("T", "S")).expect("first forwarded");
        assert_eq!(first.occurrences, 1);
        assert!(dedup.process(item("T", "S")).is_none(), "duplicate suppressed");
        assert!(dedup.process(item("T", "S")).is_none());
        assert_eq!(dedup.get_occurrence_count("T", "S"), 3);
        assert_eq!(dedup.get_occurrence_count("missing", "none"), 0);
    }

    #[test]
    fn colon_boundary_titles_do_not_collide() {
        let dedup = ActivityDeduplicator::new(60_000);
        assert!(dedup.process(item("a:b", "c")).is_some());
        assert!(dedup.process(item("a", "b:c")).is_some(), "distinct pair must not dedupe");
    }
}
