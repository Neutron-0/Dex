//! Activity Subsystem Root
//!
//! Provides event normalization, milestone deduplication, transport bus, and timeline store.

pub mod bus;
pub mod deduplicator;
pub mod normalizer;
pub mod timeline;
pub mod types;

pub use bus::ActivityBus;
pub use deduplicator::ActivityDeduplicator;
pub use normalizer::ActivityNormalizer;
pub use timeline::TimelineStore;
pub use types::{ActivityCorrelation, ActivityItem, ActivitySeverity, ActivitySource, ActivityStatus};
