//! Dumb Activity Transport Bus
//!
//! Simple broadcast channel for distributing normalized and deduplicated ActivityItems.
//! Transport only — does not own authoritative state, make attention decisions, or persist records.

use super::types::ActivityItem;
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct ActivityBus {
    sender: broadcast::Sender<ActivityItem>,
}

impl ActivityBus {
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity);
        Self { sender }
    }

    /// Publish a normalized activity to all subscribers
    pub fn publish(&self, item: ActivityItem) -> usize {
        self.sender.send(item).unwrap_or(0)
    }

    /// Subscribe to the activity event stream
    pub fn subscribe(&self) -> broadcast::Receiver<ActivityItem> {
        self.sender.subscribe()
    }
}

impl Default for ActivityBus {
    fn default() -> Self {
        Self::new(256)
    }
}
