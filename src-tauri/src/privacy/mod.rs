//! Privacy & Context Permission Subsystem Root

pub mod gate;
pub mod types;

pub use gate::{PrivacyError, PrivacyGate};
pub use types::{ContextRequest, PrivacyPolicy, PurposeTag, SignalType};
