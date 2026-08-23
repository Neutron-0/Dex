//! Strongly Typed Execution Event Stream
//!
//! Discriminated event union broadcast over Tauri IPC for real-time state projection.

use serde::{Deserialize, Serialize};
use super::state::ExecutionPlan;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ExecutionEvent {
    ExecutionStarted {
        execution_id: String,
        goal: String,
        timestamp_ms: u64,
    },
    PlanCreated {
        execution_id: String,
        plan: ExecutionPlan,
        timestamp_ms: u64,
    },
    PlanUpdated {
        execution_id: String,
        plan: ExecutionPlan,
        reason: String,
        timestamp_ms: u64,
    },
    StepStarted {
        execution_id: String,
        step_id: String,
        step_number: usize,
        tool_name: Option<String>,
        intent: String,
        timestamp_ms: u64,
    },
    ToolCalled {
        execution_id: String,
        step_id: String,
        tool_name: String,
        args_summary: String,
        timestamp_ms: u64,
    },
    ToolProgress {
        execution_id: String,
        step_id: String,
        message: String,
        progress_pct: Option<f32>,
        timestamp_ms: u64,
    },
    ToolCompleted {
        execution_id: String,
        step_id: String,
        tool_name: String,
        observation_summary: String,
        payload_ref: Option<String>,
        duration_ms: u64,
        timestamp_ms: u64,
    },
    ObservationReceived {
        execution_id: String,
        step_id: String,
        observation: String,
        timestamp_ms: u64,
    },
    DecisionMade {
        execution_id: String,
        thought: String,
        action: String,
        timestamp_ms: u64,
    },
    ApprovalRequested {
        execution_id: String,
        step_id: String,
        tool_name: String,
        description: String,
        args_json: String,
        timestamp_ms: u64,
    },
    ApprovalResolved {
        execution_id: String,
        step_id: String,
        approved: bool,
        timestamp_ms: u64,
    },
    StepCompleted {
        execution_id: String,
        step_id: String,
        step_number: usize,
        observation_summary: Option<String>,
        timestamp_ms: u64,
    },
    StepFailed {
        execution_id: String,
        step_id: String,
        step_number: usize,
        error: String,
        timestamp_ms: u64,
    },
    ExecutionPaused {
        execution_id: String,
        timestamp_ms: u64,
    },
    ExecutionResumed {
        execution_id: String,
        timestamp_ms: u64,
    },
    ExecutionCompleted {
        execution_id: String,
        final_answer: String,
        total_duration_ms: u64,
        timestamp_ms: u64,
    },
    ExecutionFailed {
        execution_id: String,
        error: String,
        timestamp_ms: u64,
    },
    ExecutionCancelled {
        execution_id: String,
        timestamp_ms: u64,
    },
}
