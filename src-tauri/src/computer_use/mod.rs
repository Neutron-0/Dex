//! Unified Computer-Use Intelligence Subsystem
//!
//! Integrates Win32, UI Automation (UIA), Set-of-Mark (SOM), Browser CDP/DOM,
//! and VLM perception into a single closed-loop `OBSERVE -> PLAN -> ACT -> VERIFY -> RECOVER`
//! engine governed by a 5-tier Autonomy & Permission Policy.

pub mod autonomy;
pub mod engine;
pub mod perception;
pub mod routines;

pub use autonomy::{
    active_max_tier, set_active_max_tier, AutonomyDecision, AutonomyPolicy, AutonomyTier,
};
pub use engine::{
    ActionOutcome, ActionPrimitive, ActionRequest, ComputerUseEngine, ExecutionTraceEntry,
    VerificationSpec,
};
pub use perception::{
    DesktopObservation, GroundedTarget, MonitorMetrics, ObservedElement, PerceptionBackend,
    UnifiedPerceptionEngine, WindowRect,
};
