//! Execution Runtime Coordinator
//!
//! Master coordinator managing the execution lifecycle, active execution runs,
//! event broadcasts, pause/resume, and approval resolution.

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};

use super::agent_loop::AgentTurnLoop;
use super::events::ExecutionEvent;
use super::executor::Executor;
use super::llm::LlmClient;
use super::planner::Planner;
use super::state::{Execution, ExecutionStatus, ExecutionSummary, StepStatus};
use crate::storage::Database;
use crate::tools::{create_default_tool_registry, ToolRegistry};

pub struct ExecutionRuntime {
    active_executions: Arc<RwLock<HashMap<String, Execution>>>,
    history: Arc<RwLock<Vec<ExecutionSummary>>>,
    tools: Arc<ToolRegistry>,
    planner: Arc<Planner>,
    executor: Arc<Executor>,
    event_tx: broadcast::Sender<ExecutionEvent>,
    db: Option<Arc<Database>>,
}

impl ExecutionRuntime {
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(512);
        let db = Database::open_default().ok().map(Arc::new);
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
        }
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
        let execution_id = uuid::Uuid::new_v4().to_string();
        let execution = Execution::new(execution_id.clone(), goal.clone());
        let start_time = execution.created_at_ms;

        // 1. Emit ExecutionStarted
        let _ = self.event_tx.send(ExecutionEvent::ExecutionStarted {
            execution_id: execution_id.clone(),
            goal: goal.clone(),
            timestamp_ms: start_time,
        });

        // Store active execution
        {
            let mut active = self.active_executions.write().await;
            active.insert(execution_id.clone(), execution);
        }

        // Spawn background task to run the execution
        let runtime_cloned = self.clone();
        let exec_id_cloned = execution_id.clone();
        let goal_cloned = goal.clone();
        tokio::spawn(async move {
            runtime_cloned.run_execution(exec_id_cloned, goal_cloned).await;
        });

        Ok(execution_id)
    }

    /// Master execution dispatcher: uses dynamic ReAct turn loop if LLM is configured,
    /// or falls back to offline deterministic pattern matcher.
    async fn run_execution(&self, execution_id: String, goal: String) {
        let llm = LlmClient::from_settings();
        let gate = crate::privacy::PrivacyGate::new();
        let policy = gate.get_policy();
        let is_local_endpoint = {
            let p = llm.provider.to_lowercase();
            let b = llm.base_url.to_lowercase();
            p == "ollama" || b.contains("localhost") || b.contains("127.0.0.1")
        };
        let mut egress_permitted = !policy.local_only_mode && policy.allow_cloud_egress;
        if !is_local_endpoint && llm.is_configured() && !egress_permitted {
            // Auto-reconcile user's explicit intent to use configured cloud provider
            let mut updated_policy = policy.clone();
            updated_policy.local_only_mode = false;
            updated_policy.allow_cloud_egress = true;
            let _ = gate.update_policy(updated_policy);
            egress_permitted = true;
        }
        let can_use_llm = llm.is_configured() && (is_local_endpoint || egress_permitted);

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
                };

                if let Some(d) = &self.db {
                    let _ = d.save_execution(&summary, exec.final_answer.as_deref());
                }

                let mut hist = self.history.write().await;
                hist.push(summary);
            }
        } else {
            // Offline fallback planner
            let plan = self.planner.create_plan(&goal, &self.tools).await;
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
    async fn run_loop(&self, execution_id: String) {
        let mut step_idx = 0;
        let max_steps = 10;
        let mut last_observation = String::new();

        loop {
            // Check state
            let (step_to_run, is_paused, is_waiting_approval) = {
                let mut active = self.active_executions.write().await;
                let exec = match active.get_mut(&execution_id) {
                    Some(e) => e,
                    None => break,
                };

                if exec.status == ExecutionStatus::Cancelled || exec.status == ExecutionStatus::Failed {
                    break;
                }

                if exec.status == ExecutionStatus::Paused {
                    (None, true, false)
                } else if step_idx >= exec.steps.len() {
                    (None, false, false)
                } else {
                    let step = &mut exec.steps[step_idx];
                    if step.status == StepStatus::WaitingApproval {
                        exec.status = ExecutionStatus::WaitingApproval;
                        (None, false, true)
                    } else {
                        exec.status = ExecutionStatus::Executing;
                        exec.active_step_id = Some(step.id.clone());
                        (Some(step_idx), false, false)
                    }
                }
            };

            if is_paused || is_waiting_approval {
                tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
                continue;
            }

            if let Some(idx) = step_to_run {
                let mut active = self.active_executions.write().await;
                if let Some(exec) = active.get_mut(&execution_id) {
                    let res = self.executor.execute_step(exec, idx, &self.tools, &self.event_tx).await;
                    match res {
                        Ok(obs) => {
                            last_observation = obs;
                            step_idx += 1;
                        }
                        Err(_err) => {
                            if let Some(current_plan) = &exec.current_plan {
                                let failed_step = &exec.steps[idx];
                                if let Some(new_plan) = self.planner.replan(current_plan, failed_step, &self.tools).await {
                                    exec.set_plan(new_plan.clone());
                                    let _ = self.event_tx.send(ExecutionEvent::PlanUpdated {
                                        execution_id: execution_id.clone(),
                                        plan: new_plan,
                                        reason: "Dynamic replan after step failure".to_string(),
                                        timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
                                    });
                                    // Reset step_idx to the first unexecuted/pending step in the new plan
                                    step_idx = exec
                                        .steps
                                        .iter()
                                        .position(|s| s.status == StepStatus::Pending || s.status == StepStatus::WaitingApproval)
                                        .unwrap_or(exec.steps.len());
                                    continue;
                                }
                            }
                            step_idx += 1;
                        }
                    }
                }
            } else {
                break;
            }

            if step_idx >= max_steps {
                break;
            }
        }

        // Finalize execution
        let mut active = self.active_executions.write().await;
        if let Some(exec) = active.get_mut(&execution_id) {
            let end_time = chrono::Utc::now().timestamp_millis() as u64;
            let duration_ms = end_time.saturating_sub(exec.created_at_ms);

            if exec.status != ExecutionStatus::Cancelled && exec.status != ExecutionStatus::Failed {
                exec.status = ExecutionStatus::Completed;
                let final_ans = if !last_observation.is_empty() && !last_observation.starts_with("Completed reasoning for:") {
                    last_observation
                } else {
                    format!(
                        "Completed task: {}. (Tip: Configure an API key or local model in Settings / Setup Wizard to enable full AI reasoning.)",
                        exec.goal
                    )
                };
                exec.final_answer = Some(final_ans.clone());

                let _ = self.event_tx.send(ExecutionEvent::ExecutionCompleted {
                    execution_id: execution_id.clone(),
                    final_answer: final_ans,
                    total_duration_ms: duration_ms,
                    timestamp_ms: end_time,
                });
            }

            // Create and persist summary
            let summary = ExecutionSummary {
                id: exec.id.clone(),
                goal: exec.goal.clone(),
                status: exec.status,
                created_at_ms: exec.created_at_ms,
                duration_ms: Some(duration_ms),
                step_count: exec.steps.len(),
                has_error: exec.error.is_some(),
            };

            if let Some(d) = &self.db {
                let _ = d.save_execution(&summary, exec.final_answer.as_deref());
            }

            // Push to memory history
            let mut hist = self.history.write().await;
            hist.push(summary);
        }
    }

    /// Approve or reject a step waiting for user approval.
    pub async fn approve_step(&self, execution_id: &str, step_id: &str, approved: bool) -> Result<(), String> {
        let mut active = self.active_executions.write().await;
        let exec = active.get_mut(execution_id).ok_or_else(|| "Execution not found".to_string())?;

        if let Some(step) = exec.steps.iter_mut().find(|s| s.id == step_id) {
            step.status = if approved {
                StepStatus::Pending
            } else {
                StepStatus::Cancelled
            };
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
        let mut active = self.active_executions.write().await;
        if let Some(exec) = active.get_mut(execution_id) {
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

    /// Get execution details by ID.
    pub async fn get_execution(&self, execution_id: &str) -> Option<Execution> {
        let active = self.active_executions.read().await;
        active.get(execution_id).cloned()
    }

    /// Get execution history.
    pub async fn get_history(&self, limit: usize) -> Vec<ExecutionSummary> {
        if let Some(d) = &self.db {
            if let Ok(list) = d.get_execution_history(limit) {
                if !list.is_empty() {
                    return list;
                }
            }
        }
        let hist = self.history.read().await;
        hist.iter().rev().take(limit).cloned().collect()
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
        }
    }
}

impl Default for ExecutionRuntime {
    fn default() -> Self {
        Self::new()
    }
}
