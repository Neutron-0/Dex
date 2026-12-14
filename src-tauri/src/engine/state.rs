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
    /// Plan-approval gate (Settings → require_plan_approval, captured at
    /// start): park before the first step until the user approves the
    /// whole plan. Planned path only; ReAct turns have no upfront plan.
    #[serde(default)]
    pub plan_gate_required: bool,
    /// `None` until decided, `Some(true)` approved, `Some(false)` rejected
    /// (rejection fails the execution before any step runs).
    #[serde(default)]
    pub plan_approved: Option<bool>,
    /// In-memory cache of large payloads (e.g. screenshots, full web dumps).
    /// Bounded by [`MAX_PAYLOAD_ENTRIES`]/[`MAX_PAYLOAD_BYTES`] with
    /// oldest-first eviction — the ReAct path previously retained every
    /// screenshot of every run in the active map (up to ~100 executions),
    /// which grows without bound over a long session.
    #[serde(skip)]
    pub payload_store: HashMap<String, serde_json::Value>,
    /// Insertion order of `payload_store` keys (oldest first) for eviction.
    #[serde(skip)]
    pub payload_order: Vec<String>,
    /// Estimated serialized size per payload key, for the byte budget.
    #[serde(skip)]
    pub payload_sizes: HashMap<String, usize>,
}

/// Maximum retained payloads per execution.
pub const MAX_PAYLOAD_ENTRIES: usize = 16;
/// Maximum retained payload bytes (estimated serialized) per execution, so a
/// screenshot-heavy run stays near ~16 MB instead of growing per step.
pub const MAX_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;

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
            plan_gate_required: false,
            plan_approved: None,
            payload_store: HashMap::new(),
            payload_order: Vec::new(),
            payload_sizes: HashMap::new(),
        }
    }

    pub fn set_plan(&mut self, plan: ExecutionPlan) {
        let now = chrono::Utc::now().timestamp_millis() as u64;
        self.updated_at_ms = now;
        self.steps = plan.steps.clone();
        self.current_plan = Some(plan.clone());
        self.plan_history.push(plan);
    }

    /// Store a large tool payload under a budget: at most
    /// [`MAX_PAYLOAD_ENTRIES`] entries and [`MAX_PAYLOAD_BYTES`] estimated
    /// serialized bytes, evicting oldest first. A single payload larger than
    /// the whole byte budget is kept (with everything else evicted) so the
    /// most recent screenshot is always inspectable.
    pub fn store_payload(&mut self, key: String, data: serde_json::Value) {
        let size = serde_json::to_string(&data).map(|s| s.len()).unwrap_or(0);
        // Hard ceiling: a single payload beyond 4× the whole byte budget
        // is dropped instead of retained unbounded (the newest-payload
        // exemption below only stretches to this bound).
        if size > MAX_PAYLOAD_BYTES * 4 {
            self.payload_store.remove(&key);
            self.payload_order.retain(|k| k != &key);
            self.payload_sizes.remove(&key);
            return;
        }
        if self.payload_store.insert(key.clone(), data).is_some() {
            self.payload_order.retain(|k| k != &key);
        }
        self.payload_sizes.insert(key.clone(), size);
        self.payload_order.push(key);
        self.trim_payloads();
    }

    pub fn get_payload(&self, key: &str) -> Option<&serde_json::Value> {
        self.payload_store.get(key)
    }

    /// Estimated total serialized bytes currently retained.
    pub fn payload_bytes(&self) -> usize {
        self.payload_sizes.values().sum()
    }

    fn trim_payloads(&mut self) {
        while self.payload_order.len() > 1
            && (self.payload_order.len() > MAX_PAYLOAD_ENTRIES
                || self.payload_bytes() > MAX_PAYLOAD_BYTES)
        {
            let oldest = self.payload_order.remove(0);
            self.payload_store.remove(&oldest);
            self.payload_sizes.remove(&oldest);
        }
    }

    /// Copy another execution's bounded payload state into this one. Use at
    /// sync sites instead of assigning `payload_store` directly, which would
    /// desync the order/size indexes used for eviction.
    pub fn sync_payloads_from(&mut self, other: &Execution) {
        self.payload_store = other.payload_store.clone();
        self.payload_order = other.payload_order.clone();
        self.payload_sizes = other.payload_sizes.clone();
    }

    /// Drop all retained payloads (order/size indexes stay consistent).
    pub fn clear_payloads(&mut self) {
        self.payload_store.clear();
        self.payload_order.clear();
        self.payload_sizes.clear();
    }
}

/// Sentinel step id used for whole-plan approval events. It never matches a
/// real step, so step-keyed UI projections treat it as plan-level state.
pub const PLAN_APPROVAL_STEP_ID: &str = "__plan__";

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

#[cfg(test)]
mod payload_store_tests {
    use super::*;

    fn exec() -> Execution {
        Execution::new("test-exec".to_string(), "goal".to_string())
    }

    #[test]
    fn payload_store_evicts_oldest_past_entry_cap() {
        let mut e = exec();
        for i in 0..(MAX_PAYLOAD_ENTRIES + 4) {
            e.store_payload(format!("shot_{i}"), serde_json::json!({ "v": i }));
        }
        assert_eq!(e.payload_store.len(), MAX_PAYLOAD_ENTRIES);
        assert!(e.get_payload("shot_0").is_none(), "oldest must be evicted");
        assert!(e.get_payload("shot_3").is_none());
        assert!(e.get_payload("shot_4").is_some(), "newest window retained");
        assert_eq!(e.payload_order.len(), e.payload_store.len());
        assert_eq!(e.payload_sizes.len(), e.payload_store.len());
    }

    #[test]
    fn payload_store_evicts_by_bytes_and_keeps_single_oversize() {
        let mut e = exec();
        let blob = "x".repeat(1024 * 1024);
        for i in 0..20 {
            e.store_payload(format!("big_{i}"), serde_json::json!({ "base64_png": blob }));
        }
        assert!(
            e.payload_bytes() <= MAX_PAYLOAD_BYTES + blob.len() + 64,
            "byte budget must hold (allowing the newest entry): {}",
            e.payload_bytes()
        );
        assert!(e.payload_store.len() < 20, "oversize entries must evict");
        assert!(e.get_payload("big_19").is_some(), "newest kept");

        // One payload bigger than the whole budget: kept alone, not dropped.
        let mut e2 = exec();
        let huge = "y".repeat(MAX_PAYLOAD_BYTES + 1024);
        e2.store_payload("huge".to_string(), serde_json::json!({ "base64_png": huge }));
        assert!(e2.get_payload("huge").is_some());
        assert_eq!(e2.payload_order, vec!["huge".to_string()]);
    }

    #[test]
    fn payload_overwrite_refreshes_recency_and_clear_resets() {
        let mut e = exec();
        for i in 0..MAX_PAYLOAD_ENTRIES {
            e.store_payload(format!("k{i}"), serde_json::json!({ "v": i }));
        }
        // Refreshing the oldest key makes it newest, so the next insert
        // evicts the new oldest (k1), not the refreshed k0.
        e.store_payload("k0".to_string(), serde_json::json!({ "v": 999 }));
        e.store_payload("new".to_string(), serde_json::json!({ "v": 1 }));
        assert!(e.get_payload("k0").is_some(), "refreshed key must survive");
        assert!(e.get_payload("k1").is_none(), "new oldest must be evicted");
        assert_eq!(e.payload_store.len(), MAX_PAYLOAD_ENTRIES);

        e.clear_payloads();
        assert!(e.payload_store.is_empty());
        assert!(e.payload_order.is_empty());
        assert_eq!(e.payload_bytes(), 0);
    }

    #[test]
    fn sync_payloads_from_keeps_indexes_consistent() {
        let mut src = exec();
        for i in 0..5 {
            src.store_payload(format!("s{i}"), serde_json::json!({ "v": i }));
        }
        let mut dst = exec();
        dst.sync_payloads_from(&src);
        assert_eq!(dst.payload_order, src.payload_order);
        assert_eq!(dst.payload_bytes(), src.payload_bytes());
        // Eviction still works on the synced copy.
        for i in 5..(MAX_PAYLOAD_ENTRIES + 2) {
            dst.store_payload(format!("s{i}"), serde_json::json!({ "v": i }));
        }
        assert_eq!(dst.payload_store.len(), MAX_PAYLOAD_ENTRIES);
        assert!(dst.get_payload("s0").is_none());
    }
}
