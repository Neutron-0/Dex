//! Execution Engine Domain Model
//!
//! Authoritative domain state for execution lifecycle, dynamic multi-step plans,
//! dependencies, observations, decisions, approvals, and plan versioning.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Overall lifecycle status of an execution run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Idle,
    Received,
    Understanding,
    Planning,
    Executing,
    WaitingApproval,
    Observing,
    Deciding,
    Verifying,
    Recovering,
    Replanning,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

/// Status of an individual execution step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    WaitingApproval,
    Executing,
    Success,
    Failed,
    Skipped,
    Cancelled,
}

/// Relationship between steps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DependencyType {
    /// Step cannot start until prerequisite completes successfully.
    ControlFlow,
    /// Output data from prerequisite is piped into input argument of this step.
    DataFlow {
        output_key: String,
        input_arg: String,
    },
}

/// Dependency specification for a step.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecutionDependency {
    pub prerequisite_step_id: String,
    pub dependency_type: DependencyType,
}

/// An individual execution step in the plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionStep {
    pub id: String,
    pub step_number: usize,
    pub plan_version: usize,
    pub intent: String,
    pub thought: String,
    pub tool_name: Option<String>,
    pub tool_arguments: Option<serde_json::Value>,
    pub dependencies: Vec<ExecutionDependency>,
    /// Lightweight summary of the observation for events / display.
    pub observation_summary: Option<String>,
    /// Optional reference key if the observation is a large payload.
    pub payload_ref: Option<String>,
    pub status: StepStatus,
    pub requires_approval: bool,
    /// When the user approved this step (planned path). The executor refuses
    /// approval-gated steps without this record, so a forged/stale Pending
    /// status alone cannot authorize dispatch. Absent in older serialized
    /// executions -> serde default None.
    #[serde(default)]
    pub approved_at_ms: Option<u64>,
    pub started_at_ms: Option<u64>,
    pub completed_at_ms: Option<u64>,
    pub error: Option<String>,
}

impl ExecutionStep {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        step_number: usize,
        plan_version: usize,
        intent: String,
        thought: String,
        tool_name: Option<String>,
        tool_arguments: Option<serde_json::Value>,
        requires_approval: bool,
    ) -> Self {
        Self {
            id,
            step_number,
            plan_version,
            intent,
            thought,
            tool_name,
            tool_arguments,
            dependencies: Vec::new(),
            observation_summary: None,
            payload_ref: None,
            status: if requires_approval {
                StepStatus::WaitingApproval
            } else {
                StepStatus::Pending
            },
            requires_approval,
            approved_at_ms: None,
            started_at_ms: None,
            completed_at_ms: None,
            error: None,
        }
    }
}

/// A versioned plan produced by the Planner.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub version: usize,
    pub goal: String,
    pub steps: Vec<ExecutionStep>,
    pub created_at_ms: u64,
    pub replan_reason: Option<String>,
}

/// Full authoritative state of an Execution run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Execution {
    pub id: String,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub goal: String,
    pub status: ExecutionStatus,
    /// Active plan
    pub current_plan: Option<ExecutionPlan>,
    /// History of all plan versions for this run (Plan v1, Plan v2...)
    pub plan_history: Vec<ExecutionPlan>,
    /// Flat list of all steps executed or planned across all versions
    pub steps: Vec<ExecutionStep>,
    /// Step ID currently active/running (if any)
    pub active_step_id: Option<String>,
    /// Final natural language synthesis / result
    pub final_answer: Option<String>,
    pub error: Option<String>,
    /// Dry-run preview: plan and simulate every step without dispatching
    /// any tool. Nothing actuates; step observations describe what would run.
    #[serde(default)]
    pub dry_run: bool,
    /// In-memory cache of large payloads (e.g. screenshots, full web dumps)
    #[serde(skip)]
    pub payload_store: HashMap<String, serde_json::Value>,
}

impl Execution {
    pub fn new(id: String, goal: String) -> Self {
        let now = chrono::Utc::now().timestamp_millis() as u64;
        Self {
            id,
            created_at_ms: now,
            updated_at_ms: now,
            goal,
            status: ExecutionStatus::Received,
            current_plan: None,
            plan_history: Vec::new(),
            steps: Vec::new(),
            active_step_id: None,
            final_answer: None,
            error: None,
            dry_run: false,
            payload_store: HashMap::new(),
        }
    }

    pub fn set_plan(&mut self, plan: ExecutionPlan) {
        let now = chrono::Utc::now().timestamp_millis() as u64;
        self.updated_at_ms = now;
        self.steps = plan.steps.clone();
        self.current_plan = Some(plan.clone());
        self.plan_history.push(plan);
    }

    pub fn store_payload(&mut self, key: String, data: serde_json::Value) {
        self.payload_store.insert(key, data);
    }

    pub fn get_payload(&self, key: &str) -> Option<&serde_json::Value> {
        self.payload_store.get(key)
    }
}

/// Lightweight summary of an execution for history listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionSummary {
    pub id: String,
    pub goal: String,
    pub status: ExecutionStatus,
    pub created_at_ms: u64,
    pub duration_ms: Option<u64>,
    pub step_count: usize,
    pub has_error: bool,
    #[serde(default)]
    pub dry_run: bool,
}
