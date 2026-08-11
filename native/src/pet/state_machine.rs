//! Pet state machine — decides the active visual state from a priority queue.
//!
//! Mirrors the reference `state-priority.js`: events push (state, source,
//! priority, ttl) entries; the active state is the lowest-priority non-expired
//! entry, falling back to idle when the queue is empty.

use std::collections::VecDeque;
use std::time::Instant;

use super::states::{EventSource, PetState};

/// A queued state request with expiry.
#[allow(dead_code)]
pub struct StateRequest {
    pub state: PetState,
    pub source: EventSource,
    pub priority: i32,
    pub created_at: Instant,
    pub expires: Option<Instant>,
}

/// Priority-based state machine for the pet's visual mood.
#[derive(Default)]
pub struct PetStateMachine {
    queue: VecDeque<StateRequest>,
    /// The state shown when nothing else is active.
    pub fallback: PetState,
}

impl PetStateMachine {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            fallback: PetState::Idle,
        }
    }

    /// Push a state request onto the priority queue.
    pub fn push(&mut self, state: PetState, source: EventSource) {
        let priority = state.priority();
        let ttl = state.default_ttl();
        let expires = ttl.map(|d| Instant::now() + d);
        // Remove any existing request for the *same state* if it's still active
        // so the newest occurrence refreshes its TTL.
        self.queue
            .retain(|r| r.state != state || r.expires.is_some_and(|e| e < Instant::now()));
        self.queue.push_back(StateRequest {
            state,
            source,
            priority,
            created_at: Instant::now(),
            expires,
        });
        self.prune();
    }

    /// Prune expired entries.
    fn prune(&mut self) {
        let now = Instant::now();
        self.queue.retain(|r| r.expires.is_none_or(|e| e > now));
    }

    /// Resolve the current active state.
    pub fn current(&mut self) -> PetState {
        self.prune();
        self.queue
            .iter()
            .min_by_key(|r| r.priority)
            .map(|r| r.state)
            .unwrap_or(self.fallback)
    }

    /// Clear all state requests (e.g. returning to idle).
    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.queue.clear();
    }
}
