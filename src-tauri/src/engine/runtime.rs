//! Execution Runtime Coordinator
//!
//! Master coordinator managing the execution lifecycle, active execution runs,
//! event broadcasts, pause/resume, and approval resolution.

use std::collections::HashMap;
use std::sync::Arc;
use futures_util::FutureExt as _;
use tokio::sync::{broadcast, RwLock};

use super::agent_loop::AgentTurnLoop;
use super::events::ExecutionEvent;
use super::executor::Executor;
use super::llm::LlmClient;
use super::planner::Planner;
use super::state::{Execution, ExecutionStatus, ExecutionSummary, StepStatus};
use crate::cancel::CancellationToken;
use crate::storage::Database;
use crate::tools::{create_default_tool_registry, ToolRegistry};

/// Longest accepted execution goal (characters). The goal is copied into
/// planner prompts, broadcast events and history rows; an unbounded IPC string
/// would be duplicated into every one of them.
pub const MAX_GOAL_CHARS: usize = 8_000;

/// Hard ceiling on history rows returned in one call. IPC-supplied limits are
/// clamped to this range, so a `usize::MAX` request can neither overflow
/// `limit * 2` nor turn into SQLite's `LIMIT -1` (unlimited).
const MAX_HISTORY_LIMIT: usize = 500;

/// Maximum number of live dry-run previews at any time. Dry runs do not
/// actuate, so they bypass the single-actuator guard; without this cap a
/// caller could spawn unbounded planning tasks (and LLM cost).
const MAX_CONCURRENT_DRY_RUNS: usize = 4;

pub struct ExecutionRuntime {
    active_executions: Arc<RwLock<HashMap<String, Execution>>>,
    history: Arc<RwLock<Vec<ExecutionSummary>>>,
    tools: Arc<ToolRegistry>,
    planner: Arc<Planner>,
    executor: Arc<Executor>,
    event_tx: broadcast::Sender<ExecutionEvent>,
    db: Option<Arc<Database>>,
    offline_only: bool,
    /// Per-execution cooperative cancel flags, shared with the spawned run
    /// task so in-flight tools can abort mid-dispatch (not just between steps).
    cancel_tokens: Arc<std::sync::Mutex<HashMap<String, CancellationToken>>>,
}

impl ExecutionRuntime {
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(512);
        let db = Database::shared();
        let mut initial_history = Vec::new();
        if let Some(d) = &db {
            if let Ok(loaded) = d.get_execution_history(50) {
                initial_history = loaded;
            }
        }

        Self {
            active_executions: Arc::new(RwLock::new(HashMap::new())),
            history: Arc::new(RwLock::new(initial_history)),
            tools: Arc::new(create_default_tool_registry()),
            planner: Arc::new(Planner::new()),
            executor: Arc::new(Executor::new()),
            event_tx,
            db,
            offline_only: false,
            cancel_tokens: Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }

    pub fn new_in_memory() -> Self {
        let (event_tx, _) = broadcast::channel(512);
        let db = Database::open_in_memory().ok().map(Arc::new);

        Self {
            active_executions: Arc::new(RwLock::new(HashMap::new())),
            history: Arc::new(RwLock::new(Vec::new())),
            tools: Arc::new(create_default_tool_registry()),
            planner: Arc::new(Planner::new()),
            executor: Arc::new(Executor::new()),
            event_tx,
            db,
            offline_only: false,
            cancel_tokens: Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }

    /// Isolated offline-only in-memory runtime for deterministic tests (never reads host LLM keys).
    pub fn new_offline_in_memory() -> Self {
        let mut rt = Self::new_in_memory();
        rt.offline_only = true;
        rt
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ExecutionEvent> {
        self.event_tx.subscribe()
    }

    pub fn get_event_sender(&self) -> broadcast::Sender<ExecutionEvent> {
        self.event_tx.clone()
    }

    pub fn get_tool_registry(&self) -> Arc<ToolRegistry> {
        self.tools.clone()
    }

    /// Start a new autonomous execution run for a goal.
    pub async fn start_execution(&self, goal: String) -> Result<String, String> {
        self.start_execution_with_options(goal, false).await
    }

    /// Start an execution, optionally as a dry run: the plan is built and
    /// every step is simulated (would-be tool, args preview, intent) without
    /// dispatching anything. Approval parking is skipped in dry-run because
    /// nothing actuates — the preview itself is the decision surface.
    pub async fn start_execution_with_options(
        &self,
        goal: String,
        dry_run: bool,
    ) -> Result<String, String> {
        let goal = goal.trim().to_string();
        if goal.is_empty() {
            return Err("Execution goal must not be empty".to_string());
        }
        let goal_chars = goal.chars().count();
        if goal_chars > MAX_GOAL_CHARS {
            return Err(format!(
                "Execution goal too long ({goal_chars} chars, max {MAX_GOAL_CHARS})"
            ));
        }
        let execution_id = uuid::Uuid::new_v4().to_string();
        let mut execution = Execution::new(execution_id.clone(), goal.clone());
        execution.dry_run = dry_run;
        // Capture the plan-approval setting at start (dry runs preview
        // instead of parking, so the gate never applies to them).
        execution.plan_gate_required = !dry_run
            && crate::state::settings::load_settings().require_plan_approval;
        let start_time = execution.created_at_ms;

        // Store active execution — but first enforce a single actuator.
        //
        // Two concurrent executions (IPC + bridge, or a pause/resume race)
        // would both inject keyboard/mouse input into the same desktop and
        // interleave each other's keystrokes. Dry runs dispatch nothing, so
        // they may share the desktop with a live run or with each other.
        {
            let mut active = self.active_executions.write().await;
            if !dry_run {
                if let Some((id, busy)) = active.iter().find(|(_, e)| {
                    !e.dry_run
                        && !matches!(
                            e.status,
                            ExecutionStatus::Completed
                                | ExecutionStatus::Failed
                                | ExecutionStatus::Cancelled
                        )
                }) {
                    return Err(format!(
                        "Another execution is already active ({}: {:?}, goal '{}'). \
                         Finish, resume or cancel it before starting a new one.",
                        id, busy.status, busy.goal
                    ));
                }
            } else {
                // Dry runs dispatch nothing, so they bypass the
                // single-actuator guard — but each one still plans (which
                // can call the LLM), spawns a task and retains an execution
                // record. Without a cap, a bridge client could flood the
                // runtime with previews and drive unbounded cost/state.
                let live_dry_runs = active
                    .values()
                    .filter(|e| {
                        e.dry_run
                            && !matches!(
                                e.status,
                                ExecutionStatus::Completed
                                    | ExecutionStatus::Failed
                                    | ExecutionStatus::Cancelled
                            )
                    })
                    .count();
                if live_dry_runs >= MAX_CONCURRENT_DRY_RUNS {
                    return Err(format!(
                        "Too many concurrent dry-run previews ({live_dry_runs} active, max {MAX_CONCURRENT_DRY_RUNS})"
                    ));
                }
            }
            active.insert(execution_id.clone(), execution);
        }

        // Emit only after the run is accepted, so a rejected concurrent start
        // cannot leave a phantom ExecutionStarted in the timeline.
        let _ = self.event_tx.send(ExecutionEvent::ExecutionStarted {
            execution_id: execution_id.clone(),
            goal: goal.clone(),
            timestamp_ms: start_time,
        });

        // Spawn background task to run the execution. The cancellation token
        // is bound to this task so in-flight tools can abort mid-dispatch.
        let runtime_cloned = self.clone();
        let exec_id_cloned = execution_id.clone();
        let goal_cloned = goal.clone();
        let token = CancellationToken::new();
        {
            let mut tokens = self
                .cancel_tokens
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            tokens.insert(execution_id.clone(), token.clone());
        }
        tokio::spawn(async move {
            // Drop-based cleanup so a panic inside the run still releases the
            // token map entry (a leaked entry would keep a stale cancelled
            // flag alive for an execution id that never runs again).
            let _token_guard = CancelTokenGuard {
                runtime: runtime_cloned.clone(),
                execution_id: exec_id_cloned.clone(),
            };
            // Panic recovery: without this, a panic anywhere in the run
            // (tool, planner, loop) kills the task and leaves the execution
            // non-terminal in the active map forever — wedging the
            // single-actuator slot until restart. Catch it, mark the run
            // Failed, and notify listeners.
            let run_fut = crate::cancel::scope(
                token,
                runtime_cloned.run_execution(exec_id_cloned.clone(), goal_cloned),
            );
            let outcome =
                std::panic::AssertUnwindSafe(run_fut).catch_unwind().await;
            if outcome.is_err() {
                log::error!(target: "engine", "run task for {exec_id_cloned} panicked; marking failed");
                runtime_cloned.mark_failed_after_panic(&exec_id_cloned).await;
            }
        });

        Ok(execution_id)
    }

    /// Mark a non-terminal execution Failed after its run task panicked,
    /// so the single-actuator slot is released. Terminal states are
    /// preserved (a panic after completion must not rewrite history).
    async fn mark_failed_after_panic(&self, execution_id: &str) {
        let message = "Execution panicked internally and was marked failed".to_string();
        let marked = {
            let mut active = self.active_executions.write().await;
            match active.get_mut(execution_id) {
                Some(exec)
                    if !matches!(
                        exec.status,
                        ExecutionStatus::Completed
                            | ExecutionStatus::Failed
                            | ExecutionStatus::Cancelled
                    ) =>
                {
                    exec.status = ExecutionStatus::Failed;
                    exec.error = Some(message.clone());
                    true
                }
                _ => false,
            }
        };
        if marked {
            let _ = self.event_tx.send(ExecutionEvent::ExecutionFailed {
                execution_id: execution_id.to_string(),
                error: message,
                timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
            });
        }
    }

    /// Master execution dispatcher: uses dynamic ReAct turn loop if LLM is configured,
    /// or falls back to offline deterministic pattern matcher.
    async fn run_execution(&self, execution_id: String, goal: String) {
        let llm = LlmClient::from_settings();
        let gate = crate::privacy::PrivacyGate::shared();
        // Dry runs always take the planned path: the ReAct loop actuates
        // inline per turn and cannot preview without dispatching.
        let dry_run = {
            let active = self.active_executions.read().await;
            active.get(&execution_id).map(|e| e.dry_run).unwrap_or(false)
        };
        let can_use_llm = !dry_run && !self.offline_only && llm.can_dispatch(gate);

        if can_use_llm {
            let agent_loop = AgentTurnLoop::new(
                execution_id.clone(),
                goal.clone(),
                self.tools.clone(),
                llm,
                self.event_tx.clone(),
            )
            .with_active_executions(self.active_executions.clone());

            // Fetch clone of execution to run ReAct loop
            let mut temp_exec = {
                let active = self.active_executions.read().await;
                match active.get(&execution_id) {
                    Some(e) => e.clone(),
                    None => return,
                }
            };

            let res = agent_loop.run(&mut temp_exec).await;

            let mut active = self.active_executions.write().await;
            if let Some(exec) = active.get_mut(&execution_id) {
                // Sync payloads first: moves below partially move temp_exec.
                // Tool payloads (screenshots, large observations) were
                // dropped by this sync — get_payload always returned None
                // for agent-loop executions.
                exec.sync_payloads_from(&temp_exec);
                exec.steps = temp_exec.steps;
                exec.current_plan = temp_exec.current_plan;

                let end_time = chrono::Utc::now().timestamp_millis() as u64;
                let duration_ms = end_time.saturating_sub(exec.created_at_ms);

                if exec.status != ExecutionStatus::Cancelled {
                    match res {
                        Ok(final_ans) => {
                            exec.status = ExecutionStatus::Completed;
                            exec.final_answer = Some(final_ans.clone());

                            let _ = self.event_tx.send(ExecutionEvent::ExecutionCompleted {
                                execution_id: execution_id.clone(),
                                final_answer: final_ans,
                                total_duration_ms: duration_ms,
                                timestamp_ms: end_time,
                            });
                        }
                        Err(err) => {
                            exec.status = ExecutionStatus::Failed;
                            exec.error = Some(err.clone());

                            let _ = self.event_tx.send(ExecutionEvent::ExecutionFailed {
                                execution_id: execution_id.clone(),
                                error: err,
                                timestamp_ms: end_time,
                            });
                        }
                    }
                }

                // Persist summary
                let summary = ExecutionSummary {
                    id: exec.id.clone(),
                    goal: exec.goal.clone(),
                    status: exec.status,
                    created_at_ms: exec.created_at_ms,
                    duration_ms: Some(duration_ms),
                    step_count: exec.steps.len(),
                    has_error: exec.error.is_some(),
                    dry_run: exec.dry_run,
                };

                if let Some(d) = &self.db {
                    // Persist the full step list so History can replay this
                    // run after a restart (payloads stay memory-only).
                    let steps_json = serde_json::to_string(&exec.steps).ok();
                    if let Err(e) = d.save_execution(
                        &summary,
                        exec.final_answer.as_deref(),
                        steps_json.as_deref(),
                    ) {
                        // Never swallow this: a silently dropped history
                        // row makes the run disappear after a restart.
                        log::error!(
                            target: "runtime",
                            "failed to persist execution '{}' to the local database: {e}",
                            summary.id
                        );
                    }
                }

                let mut hist = self.history.write().await;
                hist.push(summary);
                if hist.len() > 1000 {
                    let excess = hist.len() - 1000;
                    hist.drain(..excess);
                }
                drop(hist);

                // Same active-map bound as the planned path: without it,
                // agent-loop executions (and their payloads) accumulated
                // for the process lifetime.
                while active.len() > 100 {
                    let victim = active
                        .iter()
                        .find(|(_, e)| {
                            matches!(
                                e.status,
                                ExecutionStatus::Completed
                                    | ExecutionStatus::Failed
                                    | ExecutionStatus::Cancelled
                            )
                        })
                        .map(|(k, _)| k.clone());
                    match victim {
                        Some(key) => {
                            active.remove(&key);
                        }
                        None => break,
                    }
                }
            }
        } else {
            // Offline fallback planner
            let plan = if self.offline_only {
                self.planner.create_offline_plan(&goal, Some(&self.tools))
            } else {
                self.planner.create_plan(&goal, &self.tools).await
            };
            {
                let mut active = self.active_executions.write().await;
                if let Some(exec) = active.get_mut(&execution_id) {
                    exec.status = ExecutionStatus::Planning;
                    exec.set_plan(plan.clone());
                }
            }
            let _ = self.event_tx.send(ExecutionEvent::PlanCreated {
                execution_id: execution_id.clone(),
                plan,
                timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
            });

            self.run_loop(execution_id).await;
        }
    }

    /// Background step execution loop.
    ///
    /// Snapshot-based: the active-executions lock is held only briefly to
    /// decide state and merge results — never across tool execution or
    /// replanning — so cancel/approve/get stay responsive while a tool runs.
    /// (The previous implementation held the write lock for the whole step.)
    async fn run_loop(&self, execution_id: String) {
        let mut step_idx = 0usize;
        let max_steps = 10usize;
        let mut last_observation = String::new();
        let mut replans = 0usize;
        const MAX_REPLANS: usize = 2;
        const APPROVAL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);
        let mut waiting_since: Option<tokio::time::Instant> = None;
        // Separate timer for the plan gate so a long plan deliberation
        // cannot instantly expire a subsequent per-step approval.
        let mut plan_waiting_since: Option<tokio::time::Instant> = None;
        let mut last_failed = false;
        let mut failure_reason: Option<String> = None;

        enum Gate {
            Run(Box<Execution>, usize),
            Simulate(Box<Execution>, usize),
            ParkedApproval,
            ParkedPlanApproval,
            ParkedPaused,
            Advance,
            Done,
        }

        loop {
            // --- brief lock: decide next action, snapshot if runnable ---
            let gate = {
                let mut active = self.active_executions.write().await;
                let Some(exec) = active.get_mut(&execution_id) else {
                    break;
                };
                if matches!(
                    exec.status,
                    ExecutionStatus::Cancelled | ExecutionStatus::Failed | ExecutionStatus::Completed
                ) {
                    Gate::Done
                } else if exec.status == ExecutionStatus::Paused {
                    Gate::ParkedPaused
                } else if step_idx >= exec.steps.len() {
                    Gate::Done
                } else if exec.plan_gate_required && exec.plan_approved.is_none() && !exec.dry_run {
                    // Whole-plan approval gate: park before the first step
                    // until the user approves/reacts via the __plan__
                    // sentinel. Rejection fails the run (handled in
                    // approve_step) — it must not skip ahead to later steps.
                    let already_waiting =
                        exec.status == ExecutionStatus::WaitingApproval;
                    exec.status = ExecutionStatus::WaitingApproval;
                    if !already_waiting {
                        let steps_summary: Vec<serde_json::Value> = exec
                            .steps
                            .iter()
                            .enumerate()
                            .map(|(i, s)| {
                                serde_json::json!({
                                    "step": i + 1,
                                    "intent": crate::utils::truncate_str(&s.intent, 120),
                                    "tool": s.tool_name.clone().unwrap_or_else(|| "action".to_string()),
                                })
                            })
                            .collect();
                        let _ = self.event_tx.send(ExecutionEvent::ApprovalRequested {
                            execution_id: execution_id.clone(),
                            step_id: crate::engine::state::PLAN_APPROVAL_STEP_ID.to_string(),
                            tool_name: "Plan approval".to_string(),
                            description: format!(
                                "Approve the plan for '{}' ({} steps) before anything runs.",
                                exec.goal,
                                exec.steps.len()
                            ),
                            args_json: serde_json::to_string_pretty(&steps_summary)
                                .unwrap_or_default(),
                            timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
                        });
                    }
                    Gate::ParkedPlanApproval
                } else {
                    match exec.steps[step_idx].status {
                        StepStatus::WaitingApproval if exec.dry_run => {
                            // Dry run: preview instead of parking for approval.
                            exec.status = ExecutionStatus::Executing;
                            exec.active_step_id = Some(exec.steps[step_idx].id.clone());
                            Gate::Simulate(Box::new(exec.clone()), step_idx)
                        }
                        StepStatus::WaitingApproval => {
                            let already_waiting =
                                exec.status == ExecutionStatus::WaitingApproval;
                            exec.status = ExecutionStatus::WaitingApproval;
                            if !already_waiting {
                                let step = &exec.steps[step_idx];
                                let mut args_json = step
                                    .tool_arguments
                                    .as_ref()
                                    .map(|v| {
                                        serde_json::to_string_pretty(v)
                                            .unwrap_or_else(|_| v.to_string())
                                    })
                                    .unwrap_or_default();
                                // Skill execution approval must show the
                                // script being approved, not just its id.
                                if step.tool_name.as_deref() == Some("execute_skill") {
                                    if let Some(sid) = step
                                        .tool_arguments
                                        .as_ref()
                                        .and_then(|v| v.get("skill_id"))
                                        .and_then(|v| v.as_str())
                                    {
                                        if let Some(preview) =
                                            crate::skills::SkillManager::script_approval_preview(sid)
                                        {
                                            args_json = format!(
                                                "{args_json}\n\n--- script preview ---\n{preview}"
                                            );
                                        }
                                    }
                                }
                                let _ = self.event_tx.send(ExecutionEvent::ApprovalRequested {
                                    execution_id: execution_id.clone(),
                                    step_id: step.id.clone(),
                                    tool_name: step
                                        .tool_name
                                        .clone()
                                        .unwrap_or_else(|| "action".to_string()),
                                    description: step.intent.clone(),
                                    args_json,
                                    timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
                                });
                            }
                            Gate::ParkedApproval
                        }
                        StepStatus::Pending => {
                            // Dependency gate: a dependent step runs only if
                            // every prerequisite succeeded. Previously a
                            // failed/denied prerequisite was simply skipped
                            // (Advance) and the dependent actuation ran into
                            // whatever state the failure left behind.
                            let deps_ok = exec.steps[step_idx].dependencies.iter().all(|d| {
                                exec.steps
                                    .iter()
                                    .find(|s| s.id == d.prerequisite_step_id)
                                    .map(|s| s.status == StepStatus::Success)
                                    .unwrap_or(false)
                            });
                            if !deps_ok {
                                exec.steps[step_idx].status = StepStatus::Cancelled;
                                exec.steps[step_idx].error = Some(
                                    "Prerequisite step did not succeed; dependent step skipped"
                                        .to_string(),
                                );
                                step_idx += 1;
                                Gate::Advance
                            } else if exec.dry_run {
                                exec.status = ExecutionStatus::Executing;
                                exec.active_step_id = Some(exec.steps[step_idx].id.clone());
                                Gate::Simulate(Box::new(exec.clone()), step_idx)
                            } else {
                                exec.status = ExecutionStatus::Executing;
                                exec.active_step_id = Some(exec.steps[step_idx].id.clone());
                                Gate::Run(Box::new(exec.clone()), step_idx)
                            }
                        }
                        _ => {
                            // Cancelled (denied/expired), Success, or Failed:
                            // never (re)execute — advance past the step.
                            step_idx += 1;
                            Gate::Advance
                        }
                    }
                }
            };

            match gate {
                Gate::Done => break,
                Gate::Advance => {
                    waiting_since = None;
                    continue;
                }
                Gate::ParkedPaused => {
                    tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
                    continue;
                }
                Gate::ParkedApproval => {
                    let since = *waiting_since.get_or_insert_with(tokio::time::Instant::now);
                    if since.elapsed() > APPROVAL_TIMEOUT {
                        // Mirror the agent-loop deadline: deny by expiry
                        // instead of polling forever.
                        let mut active = self.active_executions.write().await;
                        if let Some(exec) = active.get_mut(&execution_id) {
                            if exec.steps.get(step_idx).map(|s| s.status.clone())
                                == Some(StepStatus::WaitingApproval)
                            {
                                exec.steps[step_idx].status = StepStatus::Cancelled;
                                exec.status = ExecutionStatus::Executing;
                                last_failed = true;
                                failure_reason =
                                    Some("Approval timed out after 300s".to_string());
                                step_idx += 1;
                            }
                        }
                        waiting_since = None;
                    } else {
                        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
                    }
                    continue;
                }
                Gate::ParkedPlanApproval => {
                    let since =
                        *plan_waiting_since.get_or_insert_with(tokio::time::Instant::now);
                    if since.elapsed() > APPROVAL_TIMEOUT {
                        // Deny by expiry: fail before any step runs.
                        let mut active = self.active_executions.write().await;
                        if let Some(exec) = active.get_mut(&execution_id) {
                            if exec.plan_approved.is_none() {
                                exec.plan_approved = Some(false);
                                exec.status = ExecutionStatus::Failed;
                                exec.error = Some(
                                    "Plan approval timed out after 300s; nothing was executed"
                                        .to_string(),
                                );
                                last_failed = true;
                                failure_reason = exec.error.clone();
                            }
                        }
                        plan_waiting_since = None;
                    } else {
                        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
                    }
                    continue;
                }
                Gate::Simulate(mut work, idx) => {
                    waiting_since = None;
                    // simulate_step takes no ToolRegistry by construction:
                    // dispatch is structurally impossible on this path.
                    match self.executor.simulate_step(&mut work, idx, &self.event_tx) {
                        Ok(obs) => {
                            last_observation = obs;
                            last_failed = false;
                            failure_reason = None;
                            step_idx += 1;
                        }
                        Err(err) => {
                            last_failed = true;
                            failure_reason = Some(err);
                            step_idx += 1;
                        }
                    }
                    {
                        let mut active = self.active_executions.write().await;
                        if let Some(entry) = active.get_mut(&execution_id) {
                            let externally_cancelled =
                                entry.status == ExecutionStatus::Cancelled;
                            let externally_paused =
                                entry.status == ExecutionStatus::Paused;
                            *entry = *work;
                            if externally_cancelled {
                                entry.status = ExecutionStatus::Cancelled;
                            } else if externally_paused {
                                entry.status = ExecutionStatus::Paused;
                            }
                        }
                    }
                    if step_idx >= max_steps {
                        break;
                    }
                }
                Gate::Run(mut work, idx) => {
                    waiting_since = None;
                    let res = self
                        .executor
                        .execute_step(&mut work, idx, &self.tools, &self.event_tx)
                        .await;
                    match res {
                        Ok(obs) => {
                            last_observation = obs;
                            last_failed = false;
                            failure_reason = None;
                            step_idx += 1;
                        }
                        Err(err) => {
                            last_failed = true;
                            failure_reason = Some(err);
                            let replanned = if replans < MAX_REPLANS {
                                match &work.current_plan {
                                    Some(plan) => {
                                        let failed_step = work.steps[idx].clone();
                                        // Authoritative statuses live in
                                        // work.steps; current_plan.steps is
                                        // the stale as-planned snapshot
                                        // (executor does not rewrite it).
                                        // Replanning from the snapshot reset
                                        // succeeded steps to Pending and the
                                        // loop replayed them from step 0.
                                        let mut authoritative = plan.clone();
                                        authoritative.steps = work.steps.clone();
                                        self.planner
                                            .replan(&authoritative, &failed_step, &self.tools)
                                            .await
                                    }
                                    None => None,
                                }
                            } else {
                                None
                            };
                            match replanned {
                                Some(new_plan) => {
                                    replans += 1;
                                    work.set_plan(new_plan.clone());
                                    let _ =
                                        self.event_tx.send(ExecutionEvent::PlanUpdated {
                                            execution_id: execution_id.clone(),
                                            plan: new_plan,
                                            reason: "Dynamic replan after step failure"
                                                .to_string(),
                                            timestamp_ms: chrono::Utc::now()
                                                .timestamp_millis()
                                                as u64,
                                        });
                                    step_idx = work
                                        .steps
                                        .iter()
                                        .position(|s| {
                                            s.status == StepStatus::Pending
                                                || s.status == StepStatus::WaitingApproval
                                        })
                                        .unwrap_or(work.steps.len());
                                }
                                None => {
                                    step_idx += 1;
                                }
                            }
                        }
                    }

                    // Merge snapshot back, preserving an external cancel or
                    // pause that arrived while the tool was running. (Pause
                    // was previously overwritten by the snapshot's Executing
                    // status and silently lost.)
                    {
                        let mut active = self.active_executions.write().await;
                        if let Some(entry) = active.get_mut(&execution_id) {
                            let externally_cancelled =
                                entry.status == ExecutionStatus::Cancelled;
                            let externally_paused =
                                entry.status == ExecutionStatus::Paused;
                            *entry = *work;
                            if externally_cancelled {
                                entry.status = ExecutionStatus::Cancelled;
                            } else if externally_paused {
                                entry.status = ExecutionStatus::Paused;
                            }
                        }
                    }

                    if step_idx >= max_steps {
                        break;
                    }
                }
            }
        }

        // Finalize execution (brief lock; DB save outside it).
        let finalized = {
            let mut active = self.active_executions.write().await;
            let Some(exec) = active.get_mut(&execution_id) else {
                return;
            };
            let end_time = chrono::Utc::now().timestamp_millis() as u64;
            let duration_ms = end_time.saturating_sub(exec.created_at_ms);
            let failed = last_failed || exec.error.is_some();

            // Steps still Pending at loop exit means the step cap (or an
            // approval timeout path) stopped the run early — that is an
            // incomplete execution, not a completion.
            let incomplete_steps = exec
                .steps
                .iter()
                .filter(|s| s.status == StepStatus::Pending)
                .count();

            if exec.status == ExecutionStatus::Cancelled {
                // Cancellation event was already emitted by cancel_execution.
            } else if incomplete_steps > 0 && !failed {
                let err = format!(
                    "Execution stopped with {incomplete_steps} step(s) incomplete (step limit reached)"
                );
                exec.status = ExecutionStatus::Failed;
                exec.error = Some(err.clone());
                let _ = self.event_tx.send(ExecutionEvent::ExecutionFailed {
                    execution_id: execution_id.clone(),
                    error: err,
                    timestamp_ms: end_time,
                });
            } else if failed {
                exec.status = ExecutionStatus::Failed;
                let err = exec
                    .error
                    .clone()
                    .or_else(|| failure_reason.clone())
                    .unwrap_or_else(|| "Execution failed".to_string());
                exec.error = Some(err.clone());
                let _ = self.event_tx.send(ExecutionEvent::ExecutionFailed {
                    execution_id: execution_id.clone(),
                    error: err,
                    timestamp_ms: end_time,
                });
            } else if exec.status != ExecutionStatus::Failed {
                exec.status = ExecutionStatus::Completed;
                let base_ans = if !last_observation.is_empty()
                    && !last_observation.starts_with("Completed reasoning for:")
                {
                    last_observation.clone()
                } else {
                    format!(
                        "Completed task: {}. (Tip: Configure an API key or local model in Settings / Setup Wizard to enable full AI reasoning.)",
                        exec.goal
                    )
                };
                let final_ans = if exec.dry_run {
                    format!("[Dry run — nothing was executed] {base_ans}")
                } else {
                    base_ans
                };
                exec.final_answer = Some(final_ans.clone());
                let _ = self.event_tx.send(ExecutionEvent::ExecutionCompleted {
                    execution_id: execution_id.clone(),
                    final_answer: final_ans,
                    total_duration_ms: duration_ms,
                    timestamp_ms: end_time,
                });
            }

            // Payloads are retained for the inspector, but bounded: the
            // store evicts oldest-first past MAX_PAYLOAD_ENTRIES/bytes
            // during the run, so a finished execution holds at most ~16 MB
            // instead of every screenshot it ever took.

            let summary = ExecutionSummary {
                id: exec.id.clone(),
                goal: exec.goal.clone(),
                status: exec.status,
                created_at_ms: exec.created_at_ms,
                duration_ms: Some(duration_ms),
                step_count: exec.steps.len(),
                has_error: exec.error.is_some()
                    || exec.steps.iter().any(|s| s.status == StepStatus::Failed),
                dry_run: exec.dry_run,
            };
            let final_answer = exec.final_answer.clone();
            let steps_json = serde_json::to_string(&exec.steps).ok();
            (summary, final_answer, steps_json)
        };

        if let Some(d) = &self.db {
            if let Err(e) = d.save_execution(
                &finalized.0,
                finalized.1.as_deref(),
                finalized.2.as_deref(),
            ) {
                log::error!(
                    target: "runtime",
                    "failed to persist execution '{}' to the local database: {e}",
                    finalized.0.id
                );
            }
        }

        {
            let mut hist = self.history.write().await;
            hist.push(finalized.0);
            if hist.len() > 1000 {
                let excess = hist.len() - 1000;
                hist.drain(..excess);
            }
        }

        // Bound the active map: evict oldest terminal entries beyond 100.
        {
            let mut active = self.active_executions.write().await;
            while active.len() > 100 {
                let victim = active
                    .iter()
                    .find(|(_, e)| {
                        matches!(
                            e.status,
                            ExecutionStatus::Completed
                                | ExecutionStatus::Failed
                                | ExecutionStatus::Cancelled
                        )
                    })
                    .map(|(k, _)| k.clone());
                match victim {
                    Some(key) => {
                        active.remove(&key);
                    }
                    None => break,
                }
            }
        }
    }


    /// Approve or reject a step waiting for user approval.
    pub async fn approve_step(&self, execution_id: &str, step_id: &str, approved: bool) -> Result<(), String> {
        let mut active = self.active_executions.write().await;
        let exec = active.get_mut(execution_id).ok_or_else(|| "Execution not found".to_string())?;

        // State precondition: only a step genuinely parked in
        // WaitingApproval may be resolved. Without this, a stale or
        // double-clicked approve could resurrect a cancelled execution
        // (status flipped back to Executing, step to Pending) and a
        // cancel on a finished execution flips it out of its terminal state.
        if exec.status != ExecutionStatus::WaitingApproval {
            return Err(format!(
                "Execution is not waiting for approval (status: {:?})",
                exec.status
            ));
        }

        // Whole-plan approval sentinel: no real step carries this id.
        if step_id == crate::engine::state::PLAN_APPROVAL_STEP_ID {
            if !exec.plan_gate_required {
                return Err("Plan approval is not pending for this execution".to_string());
            }
            if exec.plan_approved.is_some() {
                return Err("Plan approval already resolved".to_string());
            }
            exec.plan_approved = Some(approved);
            if approved {
                exec.status = ExecutionStatus::Executing;
            } else {
                // Rejecting the plan fails the run before any step runs —
                // it must not degrade into skipping just the first step.
                exec.status = ExecutionStatus::Failed;
                exec.error =
                    Some("Plan rejected by user; nothing was executed".to_string());
            }
            let _ = self.event_tx.send(ExecutionEvent::ApprovalResolved {
                execution_id: execution_id.to_string(),
                step_id: step_id.to_string(),
                approved,
                timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
            });
            return Ok(());
        }

        if let Some(step) = exec.steps.iter_mut().find(|s| s.id == step_id) {
            if step.status != StepStatus::WaitingApproval {
                return Err(format!(
                    "Step is not waiting for approval (status: {:?})",
                    step.status
                ));
            }
            step.status = if approved {
                StepStatus::Pending
            } else {
                StepStatus::Cancelled
            };
            if approved {
                step.approved_at_ms = Some(chrono::Utc::now().timestamp_millis() as u64);
            }
            exec.status = ExecutionStatus::Executing;

            let _ = self.event_tx.send(ExecutionEvent::ApprovalResolved {
                execution_id: execution_id.to_string(),
                step_id: step_id.to_string(),
                approved,
                timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
            });

            Ok(())
        } else {
            Err("Step not found".to_string())
        }
    }

    /// Cancel a running execution.
    pub async fn cancel_execution(&self, execution_id: &str) -> Result<(), String> {
        // Trip the cooperative token first: an in-flight tool (long typing,
        // polling wait) must stop even though the status flip below is only
        // observed at the next step boundary.
        let token = {
            let tokens = self
                .cancel_tokens
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            tokens.get(execution_id).cloned()
        };
        if let Some(token) = token {
            token.cancel();
        }
        let mut active = self.active_executions.write().await;
        if let Some(exec) = active.get_mut(execution_id) {
            // Terminal states are final: cancelling a completed/failed
            // execution would flip its status after the terminal event
            // already fired and corrupt history.
            if matches!(
                exec.status,
                ExecutionStatus::Completed | ExecutionStatus::Failed | ExecutionStatus::Cancelled
            ) {
                return Err(format!(
                    "Execution already finished (status: {:?})",
                    exec.status
                ));
            }
            exec.status = ExecutionStatus::Cancelled;
            let _ = self.event_tx.send(ExecutionEvent::ExecutionCancelled {
                execution_id: execution_id.to_string(),
                timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
            });
            Ok(())
        } else {
            Err("Execution not found".to_string())
        }
    }

    /// Cancel all currently running/paused/waiting executions (e.g. voice "stop" or kill switch).
    pub async fn cancel_all_active(&self) -> usize {
        let ids: Vec<String> = {
            let active = self.active_executions.read().await;
            active
                .iter()
                .filter(|(_, e)| {
                    !matches!(
                        e.status,
                        ExecutionStatus::Completed | ExecutionStatus::Failed | ExecutionStatus::Cancelled
                    )
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        let mut count = 0usize;
        for id in ids {
            if self.cancel_execution(&id).await.is_ok() {
                count += 1;
            }
        }
        count
    }

    /// Pause a running execution. The run loop parks on Paused at the next
    /// step/turn boundary; in-flight tools finish first.
    pub async fn pause_execution(&self, execution_id: &str) -> Result<(), String> {
        let mut active = self.active_executions.write().await;
        let exec = active
            .get_mut(execution_id)
            .ok_or_else(|| "Execution not found".to_string())?;
        if matches!(
            exec.status,
            ExecutionStatus::Completed
                | ExecutionStatus::Failed
                | ExecutionStatus::Cancelled
                | ExecutionStatus::Paused
        ) {
            return Err(format!(
                "Execution cannot be paused in status {:?}",
                exec.status
            ));
        }
        exec.status = ExecutionStatus::Paused;
        let _ = self.event_tx.send(ExecutionEvent::ExecutionPaused {
            execution_id: execution_id.to_string(),
            timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
        });
        Ok(())
    }

    /// Resume a paused execution.
    pub async fn resume_execution(&self, execution_id: &str) -> Result<(), String> {
        let mut active = self.active_executions.write().await;
        let exec = active
            .get_mut(execution_id)
            .ok_or_else(|| "Execution not found".to_string())?;
        if exec.status != ExecutionStatus::Paused {
            return Err(format!(
                "Execution is not paused (status: {:?})",
                exec.status
            ));
        }
        exec.status = ExecutionStatus::Executing;
        let _ = self.event_tx.send(ExecutionEvent::ExecutionResumed {
            execution_id: execution_id.to_string(),
            timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
        });
        Ok(())
    }

    /// Get execution details by ID. Falls back to the persisted history
    /// record after a restart (the active map is empty then); recovered
    /// records are forced terminal so they can never block the
    /// single-actuator slot or be mistaken for a live run.
    pub async fn get_execution(&self, execution_id: &str) -> Option<Execution> {
        {
            let active = self.active_executions.read().await;
            if let Some(exec) = active.get(execution_id) {
                return Some(exec.clone());
            }
        }

        let mut record = self.db.as_ref()?.get_execution_record(execution_id)?;
        if !matches!(
            record.status,
            ExecutionStatus::Completed | ExecutionStatus::Failed | ExecutionStatus::Cancelled
        ) {
            record.status = ExecutionStatus::Failed;
            record.error = Some(
                "Recovered from history after restart; not resumable".to_string(),
            );
        }

        let mut active = self.active_executions.write().await;
        Some(
            active
                .entry(execution_id.to_string())
                .or_insert(record)
                .clone(),
        )
    }

    /// The currently actuating execution, if any (same predicate the
    /// single-actuator start guard uses: non-dry-run and non-terminal).
    /// Voice cancel/explain must use this — `get_history` only contains
    /// *finalized* runs, so cancelling `get_history(1)` silently no-ops
    /// against an already-finished execution while a real run continues.
    /// Any non-terminal execution (live or dry-run) currently in flight.
    /// Used to refuse data wipes mid-run: a live run re-saves its summary
    /// on finalize, resurrecting wiped history behind the user's back.
    pub async fn has_live_execution(&self) -> bool {
        let active = self.active_executions.read().await;
        active.values().any(|e| {
            !matches!(
                e.status,
                ExecutionStatus::Completed
                    | ExecutionStatus::Failed
                    | ExecutionStatus::Cancelled
            )
        })
    }

    pub async fn get_active_execution(&self) -> Option<Execution> {
        let active = self.active_executions.read().await;
        active
            .values()
            .filter(|e| {
                !e.dry_run
                    && !matches!(
                        e.status,
                        ExecutionStatus::Completed
                            | ExecutionStatus::Failed
                            | ExecutionStatus::Cancelled
                    )
            })
            .max_by_key(|e| e.created_at_ms)
            .cloned()
    }

    /// Drop in-memory execution caches after a user-data wipe: the history
    /// vec and terminal entries in the active map. A live (non-terminal)
    /// execution is left untouched — it is still running and will
    /// re-finalize (and re-save) on its own. Without this, `get_history`'s
    /// memory-wins merge resurrects DB-deleted runs immediately.
    pub async fn clear_finished_caches(&self) {
        {
            let mut hist = self.history.write().await;
            hist.clear();
        }
        let mut removed_ids = Vec::new();
        {
            let mut active = self.active_executions.write().await;
            active.retain(|id, e| {
                let terminal = matches!(
                    e.status,
                    ExecutionStatus::Completed
                        | ExecutionStatus::Failed
                        | ExecutionStatus::Cancelled
                );
                if terminal {
                    removed_ids.push(id.clone());
                }
                !terminal
            });
        }
        if !removed_ids.is_empty() {
            let mut tokens = self
                .cancel_tokens
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for id in &removed_ids {
                tokens.remove(id);
            }
        }
    }

    /// Get execution history.
    pub async fn get_history(&self, limit: usize) -> Vec<ExecutionSummary> {
        // Clamp before any arithmetic: `limit` arrives from IPC, and
        // `usize::MAX * 2 + 16` overflows (panic in debug, wrap in release).
        let limit = limit.clamp(1, MAX_HISTORY_LIMIT);
        // Merge DB + memory by id (memory wins: it is fresher). Previously a
        // non-empty DB list shadowed memory entirely, hiding just-finished
        // executions whose DB save had failed or not yet landed.
        let mut by_id: HashMap<String, ExecutionSummary> = HashMap::new();
        if let Some(d) = &self.db {
            if let Ok(list) = d.get_execution_history(limit.saturating_mul(2).saturating_add(16)) {
                for item in list {
                    by_id.insert(item.id.clone(), item);
                }
            }
        }
        let hist = self.history.read().await;
        for item in hist.iter() {
            by_id.insert(item.id.clone(), item.clone());
        }
        let mut merged: Vec<ExecutionSummary> = by_id.into_values().collect();
        merged.sort_by_key(|e| std::cmp::Reverse(e.created_at_ms));
        merged.truncate(limit);
        merged
    }
}

/// Releases the cancel-token map entry when the run task exits, including on
/// panic — a leaked entry would keep a stale cancelled flag for an execution id
/// that never runs again.
struct CancelTokenGuard {
    runtime: ExecutionRuntime,
    execution_id: String,
}

impl Drop for CancelTokenGuard {
    fn drop(&mut self) {
        let mut tokens = self
            .runtime
            .cancel_tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        tokens.remove(&self.execution_id);
    }
}

impl Clone for ExecutionRuntime {
    fn clone(&self) -> Self {
        Self {
            active_executions: self.active_executions.clone(),
            history: self.history.clone(),
            tools: self.tools.clone(),
            planner: self.planner.clone(),
            executor: self.executor.clone(),
            event_tx: self.event_tx.clone(),
            db: self.db.clone(),
            offline_only: self.offline_only,
            cancel_tokens: self.cancel_tokens.clone(),
        }
    }
}

impl Default for ExecutionRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn park_synthetic_run(rt: &ExecutionRuntime, status: ExecutionStatus) {
        let mut exec = Execution::new("synthetic-busy".to_string(), "hold the desktop".to_string());
        exec.status = status;
        rt.active_executions
            .write()
            .await
            .insert(exec.id.clone(), exec);
    }

    #[tokio::test]
    async fn only_one_actuating_execution_can_run_at_a_time() {
        let rt = ExecutionRuntime::new_offline_in_memory();
        park_synthetic_run(&rt, ExecutionStatus::Executing).await;

        let err = rt
            .start_execution("cpu stats".to_string())
            .await
            .expect_err("a second actuating run must be refused");
        assert!(
            err.contains("already active"),
            "unexpected refusal message: {err}"
        );
        assert!(
            err.contains("synthetic-busy"),
            "message should name the blocking run: {err}"
        );

        // Dry runs dispatch nothing, so they stay allowed while a live run holds the desktop.
        assert!(rt
            .start_execution_with_options("preview only".to_string(), true)
            .await
            .is_ok());

        // Terminal states release the slot. "cpu stats" maps to the read-only
        // get_system_stats tool, so even if the spawned task runs briefly it
        // cannot actuate anything.
        {
            let mut active = rt.active_executions.write().await;
            active
                .get_mut("synthetic-busy")
                .expect("synthetic run present")
                .status = ExecutionStatus::Cancelled;
        }
        let started = rt
            .start_execution("cpu stats".to_string())
            .await
            .expect("a released slot must accept a new run");
        let _ = rt.cancel_execution(&started).await;
    }

    #[tokio::test]
    async fn goal_and_history_limits_are_clamped() {
        let rt = ExecutionRuntime::new_offline_in_memory();

        // Empty / whitespace goals would be planned as "do something" noise.
        assert!(rt.start_execution("   ".to_string()).await.is_err());
        assert!(rt
            .start_execution("x".repeat(MAX_GOAL_CHARS + 1))
            .await
            .is_err());

        // usize::MAX used to overflow `limit * 2 + 16` (panic in debug,
        // wrap/SQLite LIMIT -1 in release). It must clamp instead.
        assert!(rt.get_history(usize::MAX).await.len() <= MAX_HISTORY_LIMIT);
        assert!(rt.get_history(0).await.len() <= MAX_HISTORY_LIMIT);
    }

    #[tokio::test]
    async fn paused_run_still_holds_the_actuator_slot() {
        let rt = ExecutionRuntime::new_offline_in_memory();
        park_synthetic_run(&rt, ExecutionStatus::Paused).await;
        let err = rt
            .start_execution("type into the same window".to_string())
            .await
            .expect_err("a paused run can resume and actuate, so it must hold the slot");
        assert!(err.contains("already active"));
    }

    #[tokio::test]
    async fn get_active_execution_tracks_the_actuator_slot() {
        let rt = ExecutionRuntime::new_offline_in_memory();
        assert!(rt.get_active_execution().await.is_none());

        park_synthetic_run(&rt, ExecutionStatus::Executing).await;
        let active = rt
            .get_active_execution()
            .await
            .expect("executing run must be reported active");
        assert_eq!(active.id, "synthetic-busy");

        // Terminal state releases the slot (voice cancel must not target it).
        {
            let mut map = rt.active_executions.write().await;
            map.get_mut("synthetic-busy").unwrap().status = ExecutionStatus::Completed;
        }
        assert!(rt.get_active_execution().await.is_none());

        // Paused still counts (it can resume and actuate).
        {
            let mut map = rt.active_executions.write().await;
            map.get_mut("synthetic-busy").unwrap().status = ExecutionStatus::Paused;
        }
        assert!(rt.get_active_execution().await.is_some());

        // Dry runs never actuate, so they never hold the slot.
        {
            let mut map = rt.active_executions.write().await;
            let e = map.get_mut("synthetic-busy").unwrap();
            e.status = ExecutionStatus::Executing;
            e.dry_run = true;
        }
        assert!(rt.get_active_execution().await.is_none());
    }

    #[tokio::test]
    async fn panic_recovery_marks_live_run_failed_but_preserves_terminal() {
        let rt = ExecutionRuntime::new_offline_in_memory();
        park_synthetic_run(&rt, ExecutionStatus::Executing).await;

        rt.mark_failed_after_panic("synthetic-busy").await;
        let exec = rt.get_execution("synthetic-busy").await.unwrap();
        assert_eq!(exec.status, ExecutionStatus::Failed);
        assert!(
            exec.error.as_deref().unwrap_or("").contains("panicked"),
            "unexpected error: {:?}",
            exec.error
        );
        assert!(
            rt.get_active_execution().await.is_none(),
            "panicked run must release the actuator slot"
        );

        // Already-terminal executions are not rewritten.
        let mut done = Execution::new("done-1".to_string(), "goal".to_string());
        done.status = ExecutionStatus::Completed;
        rt.active_executions.write().await.insert(done.id.clone(), done);
        rt.mark_failed_after_panic("done-1").await;
        assert_eq!(
            rt.get_execution("done-1").await.unwrap().status,
            ExecutionStatus::Completed
        );

        // Unknown ids are a no-op (no panic).
        rt.mark_failed_after_panic("missing").await;
    }

    #[tokio::test]
    async fn get_execution_recovers_history_record_and_forces_terminal() {
        let rt = ExecutionRuntime::new_in_memory();
        let db = rt.db.as_ref().expect("in-memory runtime has a db");

        // A row stored with a non-terminal status (simulate a crash-time
        // write or legacy data): recovery must force it terminal so it can
        // never hold the actuator slot.
        let summary = ExecutionSummary {
            id: "hist_1".to_string(),
            goal: "was running before restart".to_string(),
            status: ExecutionStatus::Executing,
            created_at_ms: 1700000000000,
            duration_ms: None,
            step_count: 0,
            has_error: true,
            dry_run: true,
        };
        db.save_execution(&summary, Some("partial"), Some("[]")).unwrap();

        let got = rt
            .get_execution("hist_1")
            .await
            .expect("history record must be recovered");
        assert_eq!(got.status, ExecutionStatus::Failed);
        assert!(
            got.error
                .as_deref()
                .unwrap_or("")
                .contains("Recovered from history"),
            "unexpected error: {:?}",
            got.error
        );
        assert!(got.dry_run);
        assert_eq!(got.final_answer.as_deref(), Some("partial"));
        assert!(
            rt.get_active_execution().await.is_none(),
            "recovered record must not hold the actuator slot"
        );

        assert!(rt.get_execution("unknown_id").await.is_none());
    }

    #[tokio::test]
    async fn clear_finished_caches_drops_deleted_history_but_keeps_live_run() {
        let rt = ExecutionRuntime::new_in_memory();
        park_synthetic_run(&rt, ExecutionStatus::Executing).await;

        // A finished run in both caches (as after a completed execution).
        let mut done = Execution::new("done-1".to_string(), "finished goal".to_string());
        done.status = ExecutionStatus::Completed;
        rt.active_executions
            .write()
            .await
            .insert(done.id.clone(), done.clone());
        rt.history.write().await.push(ExecutionSummary {
            id: done.id.clone(),
            goal: done.goal.clone(),
            status: ExecutionStatus::Completed,
            created_at_ms: done.created_at_ms,
            duration_ms: Some(5),
            step_count: 0,
            has_error: false,
            dry_run: false,
        });
        assert_eq!(rt.get_history(10).await.len(), 1);

        rt.clear_finished_caches().await;

        assert!(rt.get_history(10).await.is_empty(), "deleted history must not resurrect from memory");
        assert!(rt.get_execution("done-1").await.is_none());
        let live = rt
            .get_active_execution()
            .await
            .expect("live run must be left untouched");
        assert_eq!(live.id, "synthetic-busy");
    }

    async fn park_plan_gated_run(rt: &ExecutionRuntime, gate: bool) -> String {
        let mut exec = Execution::new("plan-gated".to_string(), "cpu stats".to_string());
        exec.plan_gate_required = gate;
        let plan = rt.planner.create_offline_plan("cpu stats", Some(&rt.tools));
        exec.set_plan(plan);
        let id = exec.id.clone();
        rt.active_executions.write().await.insert(id.clone(), exec);
        id
    }

    async fn wait_for_status(rt: &ExecutionRuntime, id: &str, want: ExecutionStatus) {
        for _ in 0..100 {
            if let Some(e) = rt.get_execution(id).await {
                if e.status == want {
                    return;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("execution {id} never reached {want:?}");
    }

    #[tokio::test]
    async fn plan_gate_parks_until_approved_then_runs() {
        let rt = ExecutionRuntime::new_offline_in_memory();
        let id = park_plan_gated_run(&rt, true).await;

        let handle = tokio::spawn({
            let rt = rt.clone();
            let id = id.clone();
            async move { rt.run_loop(id).await }
        });

        wait_for_status(&rt, &id, ExecutionStatus::WaitingApproval).await;
        let parked = rt.get_execution(&id).await.unwrap();
        assert!(parked.plan_approved.is_none(), "gate must start undecided");
        assert_eq!(
            parked.steps[0].status,
            crate::engine::state::StepStatus::Pending,
            "no step may run before plan approval"
        );

        rt.approve_step(&id, crate::engine::state::PLAN_APPROVAL_STEP_ID, true)
            .await
            .expect("plan approval must be accepted");
        // Double resolution is refused.
        assert!(rt
            .approve_step(&id, crate::engine::state::PLAN_APPROVAL_STEP_ID, true)
            .await
            .is_err());
        // Non-plan step ids are not resolvable through the sentinel path.
        assert!(rt.approve_step(&id, "no-such-step", true).await.is_err());

        tokio::time::timeout(std::time::Duration::from_secs(15), handle)
            .await
            .expect("run_loop must finish after approval")
            .expect("run_loop task panicked");

        let done = rt.get_execution(&id).await.unwrap();
        assert_eq!(done.plan_approved, Some(true));
        assert_eq!(done.status, ExecutionStatus::Completed);
        assert_eq!(
            done.steps[0].status,
            crate::engine::state::StepStatus::Success,
            "approved plan step must execute"
        );
    }

    #[tokio::test]
    async fn plan_gate_rejection_fails_before_any_step_runs() {
        let rt = ExecutionRuntime::new_offline_in_memory();
        let id = park_plan_gated_run(&rt, true).await;

        let handle = tokio::spawn({
            let rt = rt.clone();
            let id = id.clone();
            async move { rt.run_loop(id).await }
        });

        wait_for_status(&rt, &id, ExecutionStatus::WaitingApproval).await;
        rt.approve_step(&id, crate::engine::state::PLAN_APPROVAL_STEP_ID, false)
            .await
            .expect("plan rejection must be accepted");

        tokio::time::timeout(std::time::Duration::from_secs(15), handle)
            .await
            .expect("run_loop must finish after rejection")
            .expect("run_loop task panicked");

        let done = rt.get_execution(&id).await.unwrap();
        assert_eq!(done.plan_approved, Some(false));
        assert_eq!(done.status, ExecutionStatus::Failed);
        assert!(
            done.error
                .as_deref()
                .unwrap_or("")
                .contains("Plan rejected"),
            "unexpected error: {:?}",
            done.error
        );
        assert_eq!(
            done.steps[0].status,
            crate::engine::state::StepStatus::Pending,
            "rejected plan must not execute (or skip into) any step"
        );
    }

    #[tokio::test]
    async fn plan_gate_off_runs_without_approval() {
        let rt = ExecutionRuntime::new_offline_in_memory();
        let id = park_plan_gated_run(&rt, false).await;

        let handle = tokio::spawn({
            let rt = rt.clone();
            let id = id.clone();
            async move { rt.run_loop(id).await }
        });
        tokio::time::timeout(std::time::Duration::from_secs(15), handle)
            .await
            .expect("ungated run must finish")
            .expect("run_loop task panicked");

        let done = rt.get_execution(&id).await.unwrap();
        assert_eq!(done.plan_approved, None);
        assert_eq!(done.status, ExecutionStatus::Completed);
    }
}
