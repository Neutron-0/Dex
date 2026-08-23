//! Attention Subsystem Root
//!
//! Provides DexAttentionState management, AttentionPolicy evaluation, and developer diagnostics.

pub mod diagnostics;
pub mod policy;
pub mod types;

pub use diagnostics::{AttentionDiagnostics, DiagnosticSnapshot};
pub use policy::AttentionPolicy;
pub use types::{AttentionDecision, AttentionMode, DecisionExplanation, DexAttentionState};
