//! Unified Computer-Use Intelligence Subsystem
//!
//! Integrates Win32, UI Automation (UIA), Set-of-Mark (SOM), Browser CDP/DOM,
//! and VLM perception into a single closed-loop `OBSERVE -> PLAN -> ACT -> VERIFY -> RECOVER`
//! engine governed by a 5-tier Autonomy & Permission Policy.

pub mod autonomy;
pub mod engine;
pub mod perception;

pub use autonomy::{AutonomyDecision, AutonomyPolicy, AutonomyTier};
pub use engine::{
    ActionOutcome, ActionPrimitive, ActionRequest, ComputerUseEngine, ExecutionTraceEntry,
    TaskCheckpoint, VerificationSpec,
};
pub use perception::{
    DesktopObservation, GroundedTarget, MonitorMetrics, ObservedElement, PerceptionBackend,
    UnifiedPerceptionEngine, WindowRect,
};
