//! Context Engine — Central Aggregator with TTL Freshness Caching & Invalidation

use super::collector::Win32ContextCollector;
use super::types::ContextSnapshot;
use crate::privacy::{PrivacyGate, PurposeTag};
use std::sync::RwLock;

pub struct ContextEngine {
    cached_snapshot: RwLock<Option<ContextSnapshot>>,
}

impl ContextEngine {
    pub fn new() -> Self {
        Self {
            cached_snapshot: RwLock::new(None),
        }
    }

    /// Retrieve the current context snapshot, reusing fresh cache or collecting anew
    pub fn get_snapshot(&self, purpose: PurposeTag, privacy_gate: &PrivacyGate) -> ContextSnapshot {
        // 1. Check if cached snapshot is still fresh
        if let Ok(guard) = self.cached_snapshot.read() {
            if let Some(cached) = guard.as_ref() {
                if cached.is_fresh() {
                    return cached.clone();
                }
            }
        }

        // 2. Cache is expired or absent: collect fresh snapshot
        let fresh_snapshot = Win32ContextCollector::collect(purpose, privacy_gate);

        // 3. Update cache
        if let Ok(mut guard) = self.cached_snapshot.write() {
            *guard = Some(fresh_snapshot.clone());
        }

        fresh_snapshot
    }

    /// Explicitly invalidate cached context snapshot (e.g. on window focus switch)
    pub fn invalidate(&self) {
        if let Ok(mut guard) = self.cached_snapshot.write() {
            *guard = None;
        }
    }
}

impl Default for ContextEngine {
    fn default() -> Self {
        Self::new()
    }
}
