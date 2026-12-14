//! Context Engine — Central Aggregator with TTL Freshness Caching & Invalidation

use super::collector::Win32ContextCollector;
use super::types::ContextSnapshot;
use crate::privacy::{ContextRequest, PrivacyGate, PurposeTag, SignalType};
use std::sync::{Mutex, RwLock};

pub struct ContextEngine {
    cached_snapshot: RwLock<Option<ContextSnapshot>>,
    /// Single-flight for collections: concurrent callers on a cache miss
    /// queue here and re-check freshness instead of stampeding the
    /// collector (each collect does Win32 + filesystem walks).
    collect_lock: Mutex<()>,
}

impl ContextEngine {
    pub fn new() -> Self {
        Self {
            cached_snapshot: RwLock::new(None),
            collect_lock: Mutex::new(()),
        }
    }

    /// Fresh-cache fast path, including a CURRENT policy re-check: consent
    /// revoked after the snapshot was collected must stop being served
    /// immediately, not up to the TTL later.
    fn fresh_if_permitted(
        &self,
        purpose: PurposeTag,
        privacy_gate: &PrivacyGate,
    ) -> Option<ContextSnapshot> {
        let guard = self.cached_snapshot.read().ok()?;
        let cached = guard.as_ref()?;
        if !cached.is_fresh() {
            return None;
        }
        if cached.foreground_app.is_some()
            && privacy_gate
                .check_access(&ContextRequest::new(SignalType::ForegroundApp, purpose))
                .is_err()
        {
            return None;
        }
        if cached.workspace.is_some()
            && privacy_gate
                .check_access(&ContextRequest::new(SignalType::WorkspaceInspection, purpose))
                .is_err()
        {
            return None;
        }
        Some(cached.clone())
    }

    /// Retrieve the current context snapshot, reusing fresh cache or collecting anew
    pub fn get_snapshot(&self, purpose: PurposeTag, privacy_gate: &PrivacyGate) -> ContextSnapshot {
        if let Some(fresh) = self.fresh_if_permitted(purpose, privacy_gate) {
            return fresh;
        }

        let _collect_guard = self.collect_lock.lock().unwrap_or_else(|e| e.into_inner());
        // Re-check under the single-flight lock: a queued caller may have
        // just refreshed the cache.
        if let Some(fresh) = self.fresh_if_permitted(purpose, privacy_gate) {
            return fresh;
        }

        let fresh_snapshot = Win32ContextCollector::collect(purpose, privacy_gate);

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
