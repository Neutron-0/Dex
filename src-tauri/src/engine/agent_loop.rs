//! Dynamic Multi-Turn ReAct Agent Engine
//!
//! Native Rust dynamic multi-turn execution loop with observation feedback,
//! loop churn detection, and terminal natural language synthesis.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::broadcast::Sender;
use tokio::sync::RwLock;

use super::events::ExecutionEvent;
use super::llm::LlmClient;
use super::state::{DependencyType, Execution, ExecutionDependency, ExecutionPlan, ExecutionStep, ExecutionStatus, StepStatus};
use crate::tools::ToolRegistry;

/// Loop detection state to prevent repetitive identical tool calls
#[derive(Debug, Clone, Default)]
pub struct ToolLoopDetector {
    recent_calls: VecDeque<String>,
    repeat_count: usize,
    max_repeats: usize,
}

impl ToolLoopDetector {
    pub fn new(max_repeats: usize) -> Self {
        Self {
            recent_calls: VecDeque::with_capacity(10),
            repeat_count: 0,
            max_repeats,
        }
    }

    /// Record a tool call and return true if an infinite/churn loop is detected
    pub fn record_and_check(&mut self, tool_name: &str, args: &Value) -> bool {
        let key = format!("{}:{}", tool_name, args);
        if let Some(last) = self.recent_calls.back() {
            if last == &key {
                self.repeat_count += 1;
            } else {
                self.repeat_count = 0;
            }
        }
        self.recent_calls.push_back(key);
        if self.recent_calls.len() > 10 {
            self.recent_calls.pop_front();
        }

        self.repeat_count >= self.max_repeats
    }
}

/// A parsed decision from the LLM on each turn
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentDecision {
    ToolCall {
        thought: String,
        tool_name: String,
        tool_args: Value,
    },
    FinalAnswer {
        thought: String,
        text: String,
    },
    /// Model emitted JSON-shaped output that failed to parse. The loop
    /// feeds a correction observation back instead of treating the blob
    /// as a successful final answer (which silently skipped the goal).
    InvalidFormat {
        thought: String,
        text: String,
    },
}

/// The master multi-turn ReAct agent loop
pub struct AgentTurnLoop {
    execution_id: String,
    goal: String,
    tools: Arc<ToolRegistry>,
    llm: LlmClient,
    event_tx: Sender<ExecutionEvent>,
    max_turns: usize,
    active_executions: Option<Arc<RwLock<HashMap<String, Execution>>>>,
}

impl AgentTurnLoop {
    pub fn new(
        execution_id: String,
        goal: String,
        tools: Arc<ToolRegistry>,
        llm: LlmClient,
        event_tx: Sender<ExecutionEvent>,
    ) -> Self {
        Self {
            execution_id,
            goal,
            tools,
            llm,
            event_tx,
            max_turns: 15,
            active_executions: None,
        }
    }

    /// Bind active executions map to synchronize live steps and detect real-time cancellation
    pub fn with_active_executions(
        mut self,
        active_executions: Arc<RwLock<HashMap<String, Execution>>>,
    ) -> Self {
        self.active_executions = Some(active_executions);
        self
    }

    /// Run the iterative ReAct loop until goal completion or budget exhaustion
    pub async fn run(&self, execution: &mut Execution) -> Result<String, String> {
        let mut loop_detector = ToolLoopDetector::new(3);
        let mut messages: Vec<Value> = Vec::new();
        let plan_version = 1;

        // 1. Build authoritative system prompt with available tool catalog
        let system_prompt = self.build_system_prompt();
        messages.push(json!({
            "role": "system",
            "content": system_prompt
        }));

        // 2. Initial user goal
        messages.push(json!({
            "role": "user",
            "content": format!("User Goal: {}", self.goal)
        }));

        let mut turn_count = 0;
        let mut final_answer_str = String::new();
        let mut executed_tools_count = 0usize;
        let mut failed_tools_count = 0usize;
        let mut consecutive_failures = 0u32;
        let mut last_observation_hash: Option<u64> = None;
        let mut identical_state_count = 0u32;
        let mut last_tool_failed = false;
        let mut last_tool_name: Option<String> = None;
        let mut invalid_retry_used = false;
        // Previous step id for ControlFlow dependency chaining (the field
        // was serialized but always empty on the agent path).
        let mut last_step_id: Option<String> = None;
        let autonomy = crate::computer_use::AutonomyPolicy::current();
        // Plan-approval gate for the ReAct path: there is no upfront plan
        // to approve, so the gate instead forces approval on the FIRST
        // tool call of the run (the existing approval parking does the
        // rest). Captured once at loop start like the autonomy snapshot.
        let require_plan_approval =
            crate::state::settings::load_settings().require_plan_approval;

        let all_tools = self.tools.list_definitions();

        while turn_count < self.max_turns {
            turn_count += 1;

            // Check if cancelled in execution or in shared active executions
            let is_cancelled = if execution.status == ExecutionStatus::Cancelled {
                true
            } else if let Some(ref active_map) = self.active_executions {
                let active = active_map.read().await;
                active.get(&self.execution_id).map(|e| e.status == ExecutionStatus::Cancelled).unwrap_or(false)
            } else {
                false
            };

            if is_cancelled {
                execution.status = ExecutionStatus::Cancelled;
                return Err("Execution was cancelled by user".to_string());
            }

            // Pause gate: park at the turn boundary while Paused (resume
            // flips the shared status back to Executing; cancel aborts).
            if let Some(ref active_map) = self.active_executions {
                let paused = {
                    let active = active_map.read().await;
                    active
                        .get(&self.execution_id)
                        .map(|e| e.status == ExecutionStatus::Paused)
                        .unwrap_or(false)
                };
                if paused {
                    execution.status = ExecutionStatus::Paused;
                    loop {
                        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                        let status = {
                            let active = active_map.read().await;
                            active.get(&self.execution_id).map(|e| e.status)
                        };
                        match status {
                            Some(ExecutionStatus::Paused) => continue,
                            Some(ExecutionStatus::Cancelled) => {
                                execution.status = ExecutionStatus::Cancelled;
                                return Err("Execution was cancelled by user".to_string());
                            }
                            Some(_) => break,
                            None => {
                                return Err("Execution disappeared while paused".to_string());
                            }
                        }
                    }
                    execution.status = ExecutionStatus::Executing;
                }
            }

            // Scope tools offered to Holo3.1-4B to only those relevant to this step
            let scoped_tools = select_scoped_tools(&self.goal, last_tool_name.as_deref(), &all_tools);
            let openai_tools = to_openai_tools(&scoped_tools);

            // Call local Holo3.1-4B with native function calling
            let llm_resp = match self.llm.complete_with_tools(&messages, &openai_tools).await {
                Ok(out) => out,
                Err(e) => {
                    let friendly_err = format!("Local llama-server request failed at turn {}: {}", turn_count, e);
                    let _ = self.event_tx.send(ExecutionEvent::StepFailed {
                        execution_id: self.execution_id.clone(),
                        step_id: uuid::Uuid::new_v4().to_string(),
                        step_number: turn_count,
                        error: friendly_err.clone(),
                        timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
                    });
                    return Err(friendly_err);
                }
            };

            // Re-check cancellation after the LLM await: the user may have
            // cancelled while the model was thinking; without this the
            // returned ToolCall executes anyway (side effects after cancel).
            {
                let cancelled_now = execution.status == ExecutionStatus::Cancelled
                    || match &self.active_executions {
                        Some(active_map) => {
                            let active = active_map.read().await;
                            active
                                .get(&self.execution_id)
                                .map(|e| e.status == ExecutionStatus::Cancelled)
                                .unwrap_or(false)
                        }
                        None => false,
                    };
                if cancelled_now {
                    execution.status = ExecutionStatus::Cancelled;
                    return Err("Execution was cancelled by user".to_string());
                }
            }

            // Convert native tool response + validate arguments against schema
            let decision = match llm_resp {
                crate::engine::llm::LlmToolResponse::FinalAnswer { thought, content } => {
                    invalid_retry_used = false;
                    AgentDecision::FinalAnswer {
                        thought,
                        text: content,
                    }
                }
                crate::engine::llm::LlmToolResponse::ToolCall {
                    id: _,
                    name,
                    arguments,
                    thought,
                } => {
                    if let Some(def) = all_tools.iter().find(|t| t.id == name) {
                        if let Err(schema_err) = crate::engine::llm::validate_tool_arguments(&def.input_schema, &arguments) {
                            if !invalid_retry_used {
                                invalid_retry_used = true;
                                last_tool_failed = true;
                                messages.push(json!({
                                    "role": "user",
                                    "content": format!(
                                        "TOOL ARGUMENT ERROR for '{}': {}. Expected schema: {}. Please retry with valid arguments.",
                                        name, schema_err, def.input_schema
                                    )
                                }));
                                continue;
                            }
                            return Err(format!("Holo3.1-4B produced invalid arguments for '{}' twice: {}", name, schema_err));
                        }
                        invalid_retry_used = false;
                        last_tool_name = Some(name.clone());
                        AgentDecision::ToolCall {
                            thought,
                            tool_name: name,
                            tool_args: arguments,
                        }
                    } else if !invalid_retry_used {
                        invalid_retry_used = true;
                        last_tool_failed = true;
                        let allowed: Vec<&str> = scoped_tools.iter().map(|t| t.id.as_str()).collect();
                        messages.push(json!({
                            "role": "user",
                            "content": format!(
                                "UNKNOWN TOOL '{}'. Choose only from: [{}] or provide a direct final answer.",
                                name,
                                allowed.join(", ")
                            )
                        }));
                        continue;
                    } else {
                        return Err(format!("Holo3.1-4B called unknown tool '{}' twice", name));
                    }
                }
                crate::engine::llm::LlmToolResponse::Invalid { raw, reason } => {
                    if !invalid_retry_used {
                        invalid_retry_used = true;
                        last_tool_failed = true;
                        messages.push(json!({
                            "role": "user",
                            "content": format!(
                                "FORMAT ERROR ({}). Call a tool using native function calling or reply with a clear final answer. Output began: {}",
                                reason,
                                crate::utils::truncate_str(&raw, 250)
                            )
                        }));
                        continue;
                    }
                    return Err(format!("Holo3.1-4B produced invalid output twice: {}", reason));
                }
            };

            match decision {
                AgentDecision::InvalidFormat { thought, text } => {
                    last_tool_failed = true;
                    let _ = self.event_tx.send(ExecutionEvent::DecisionMade {
                        execution_id: self.execution_id.clone(),
                        thought: thought.clone(),
                        action: "invalid_format".to_string(),
                        timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
                    });
                    messages.push(json!({
                        "role": "user",
                        "content": format!(
                            "ERROR: Your previous response was not valid decision JSON and no tool was executed. Respond with ONLY the JSON object (\"thought\" + \"action\"/\"action_input\", or \"thought\" + \"final_answer\") and no surrounding prose. Malformed output began: {}",
                            crate::utils::truncate_str(&text, 300)
                        )
                    }));
                    continue;
                }
                AgentDecision::FinalAnswer { thought, text } => {
                    if last_tool_failed && turn_count + 1 < self.max_turns {
                        messages.push(json!({
                            "role": "user",
                            "content": "SYSTEM VERIFICATION GATE: Your previous tool call failed and has not been recovered. Either run a recovery/verification step or explicitly explain the verified failure in your Final Answer."
                        }));
                        // Do NOT clear last_tool_failed here: it clears only
                        // when a later tool call succeeds. Clearing on gate
                        // trigger made the gate one-shot — a repeated
                        // FinalAnswer on the next turn was accepted.
                        continue;
                    }

                    let final_text = if failed_tools_count > 0 {
                        format!(
                            "{}\n\n[Execution Evidence: {}/{} tool actions succeeded; {} failed]",
                            text,
                            executed_tools_count.saturating_sub(failed_tools_count),
                            executed_tools_count,
                            failed_tools_count
                        )
                    } else {
                        text
                    };

                    let now_ms = chrono::Utc::now().timestamp_millis() as u64;
                    let _ = self.event_tx.send(ExecutionEvent::DecisionMade {
                        execution_id: self.execution_id.clone(),
                        thought: thought.clone(),
                        action: "final_answer".to_string(),
                        timestamp_ms: now_ms,
                    });

                    let step_id = uuid::Uuid::new_v4().to_string();
                    let mut step = ExecutionStep::new(
                        step_id.clone(),
                        turn_count,
                        plan_version,
                        "Synthesize Final Answer".to_string(),
                        thought,
                        None,
                        None,
                        false,
                    );
                    step.status = StepStatus::Success;
                    step.observation_summary = Some(final_text.clone());
                    step.completed_at_ms = Some(now_ms);
                    if let Some(prev) = &last_step_id {
                        step.dependencies.push(ExecutionDependency {
                            prerequisite_step_id: prev.clone(),
                            dependency_type: DependencyType::ControlFlow,
                        });
                    }
                    execution.steps.push(step);
                    if let Some(ref active_map) = self.active_executions {
                        let mut active = active_map.write().await;
                        if let Some(e) = active.get_mut(&self.execution_id) {
                            e.steps = execution.steps.clone();
                                    e.sync_payloads_from(execution);
                            e.final_answer = Some(final_text.clone());
                        }
                    }

                    final_answer_str = final_text;
                    break;
                }
                AgentDecision::ToolCall {
                    thought,
                    tool_name,
                    tool_args,
                } => {
                    let now_ms = chrono::Utc::now().timestamp_millis() as u64;
                    let step_id = uuid::Uuid::new_v4().to_string();

                    // Check for infinite tool churn loop
                    if loop_detector.record_and_check(&tool_name, &tool_args) {
                        let warning_msg = format!(
                            "Repeated tool call '{}' with identical arguments detected. Halting repetition.",
                            tool_name
                        );
                        messages.push(json!({
                            "role": "user",
                            "content": format!("SYSTEM ALERT: {}. Do not repeat this action. Analyze your previous observations and provide your final answer or an alternate strategy.", warning_msg)
                        }));
                        continue;
                    }

                    // Record decision
                    let _ = self.event_tx.send(ExecutionEvent::DecisionMade {
                        execution_id: self.execution_id.clone(),
                        thought: thought.clone(),
                        action: tool_name.clone(),
                        timestamp_ms: now_ms,
                    });

                    // Enforce Tier 4 AutonomyPolicy block before approval or execution
                    let (_tier, autonomy_decision) = autonomy.evaluate_tool(&tool_name, &tool_args);
                    if let crate::computer_use::AutonomyDecision::Block { reason } = autonomy_decision {
                        executed_tools_count += 1;
                        failed_tools_count += 1;
                        last_tool_failed = true;
                        messages.push(json!({
                            "role": "user",
                            "content": format!("AUTONOMY POLICY BLOCKED '{}': {}. Choose a safe, permitted alternative.", tool_name, reason)
                        }));
                        continue;
                    }

                    let requires_approval = self
                        .tools
                        .get(&tool_name)
                        .map(|t| t.requires_approval(&tool_args))
                        .unwrap_or(false)
                        || matches!(
                            autonomy_decision,
                            crate::computer_use::AutonomyDecision::RequireApproval { .. }
                        )
                        || plan_gate_first_action(
                            require_plan_approval,
                            executed_tools_count,
                        );

                    // Create execution step
                    let mut step = ExecutionStep::new(
                        step_id.clone(),
                        turn_count,
                        plan_version,
                        format!("Run tool: {}", tool_name),
                        thought.clone(),
                        Some(tool_name.clone()),
                        Some(tool_args.clone()),
                        requires_approval,
                    );
                    if let Some(prev) = &last_step_id {
                        step.dependencies.push(ExecutionDependency {
                            prerequisite_step_id: prev.clone(),
                            dependency_type: DependencyType::ControlFlow,
                        });
                    }
                    last_step_id = Some(step.id.clone());
                    step.started_at_ms = Some(now_ms);

                    let mut pushed_for_approval = false;
                    let mut approval_denied: Option<String> = None;

                    if requires_approval {
                        if let Some(ref active_map) = self.active_executions {
                            step.status = StepStatus::WaitingApproval;
                            execution.steps.push(step.clone());
                            pushed_for_approval = true;

                            {
                                let mut active = active_map.write().await;
                                if let Some(e) = active.get_mut(&self.execution_id) {
                                    e.status = ExecutionStatus::WaitingApproval;
                                    e.steps = execution.steps.clone();
                                    e.sync_payloads_from(execution);
                                }
                            }

                            let mut args_json = serde_json::to_string_pretty(&tool_args)
                                .unwrap_or_else(|_| tool_args.to_string());
                            if tool_name == "execute_skill" {
                                if let Some(sid) =
                                    tool_args.get("skill_id").and_then(|v| v.as_str())
                                {
                                    if let Some(preview) =
                                        crate::skills::SkillManager::script_approval_preview(sid)
                                    {
                                        args_json =
                                            format!("{args_json}\n\n--- script preview ---\n{preview}");
                                    }
                                }
                            }
                            let risk = crate::approval::ApprovalService::classify_risk(&tool_name, &tool_args);
                            let target = crate::approval::ApprovalService::describe_target(&tool_name, &tool_args);
                            let mut approval_rx = crate::approval::ApprovalService::shared().register(
                                crate::approval::ApprovalRequest {
                                    request_id: step_id.clone(),
                                    execution_id: self.execution_id.clone(),
                                    step_id: step_id.clone(),
                                    tool_name: tool_name.clone(),
                                    target: target.clone(),
                                    action_summary: format!("{} on {}", tool_name, target),
                                    risk,
                                },
                            );

                            let _ = self.event_tx.send(ExecutionEvent::ApprovalRequested {
                                execution_id: self.execution_id.clone(),
                                step_id: step_id.clone(),
                                tool_name: tool_name.clone(),
                                description: format!("Agent requests permission to run '{}' on '{}' ({:?} risk)", tool_name, target, risk),
                                args_json,
                                timestamp_ms: now_ms,
                            });

                            // Remote Telegram approval for risky actions when configured.
                            let current_settings = crate::state::settings::load_settings();
                            let tg_abort = if crate::telegram::is_configured(&current_settings) {
                                let tg_token = current_settings.telegram_bot_token.clone();
                                let tg_chat_id = current_settings.telegram_chat_id.clone();
                                let tg_exec_id = self.execution_id.clone();
                                let tg_step_id = step_id.clone();
                                let tg_tool = tool_name.clone();
                                let tg_intent = format!("{} -> {}", step.intent, target);
                                Some(tokio::spawn(async move {
                                    if let Ok(approved) = crate::telegram::request_approval(
                                        &tg_token,
                                        &tg_chat_id,
                                        &tg_exec_id,
                                        &tg_step_id,
                                        &tg_tool,
                                        &tg_intent,
                                        60,
                                    )
                                    .await
                                    {
                                        let _ = crate::approval::ApprovalService::shared().resolve(
                                            &tg_step_id,
                                            crate::approval::ApprovalChannel::Telegram,
                                            approved,
                                        );
                                    }
                                }).abort_handle())
                            } else {
                                None
                            };

                            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(300);
                            loop {
                                if tokio::time::Instant::now() >= deadline {
                                    let _ = crate::approval::ApprovalService::shared().resolve(
                                        &step_id,
                                        crate::approval::ApprovalChannel::Timeout,
                                        false,
                                    );
                                    approval_denied = Some("Approval request timed out after 300s".to_string());
                                    break;
                                }
                                if let Ok(dec) = approval_rx.try_recv() {
                                    if !dec.approved {
                                        approval_denied = Some(format!("Rejected via {:?}", dec.channel));
                                    }
                                    break;
                                }
                                let decision_opt = {
                                    let active = active_map.read().await;
                                    active.get(&self.execution_id).and_then(|e| {
                                        // Cancelled execution must abort NOW:
                                        // outer None takes the cancel arm below.
                                        // (Previously this returned Some(None),
                                        // which slept in the poll loop until
                                        // the 300s deadline.)
                                        if e.status == ExecutionStatus::Cancelled {
                                            None
                                        } else {
                                            e.steps.iter().find(|s| s.id == step_id).map(|s| match s.status {
                                                StepStatus::Pending => Some(true),
                                                StepStatus::Cancelled => Some(false),
                                                _ => None,
                                            })
                                        }
                                    })
                                };

                                match decision_opt {
                                    Some(Some(true)) => break,
                                    Some(Some(false)) => {
                                        approval_denied = Some("User rejected tool execution".to_string());
                                        break;
                                    }
                                    None => {
                                        if let Some(handle) = tg_abort.as_ref() {
                                            handle.abort();
                                        }
                                        // Execution cancelled
                                        execution.status = ExecutionStatus::Cancelled;
                                        return Err("Execution cancelled while waiting for approval".to_string());
                                    }
                                    Some(None) => {
                                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                                    }
                                }
                            }
                            if let Some(handle) = tg_abort {
                                handle.abort();
                            }
                        } else {
                            approval_denied = Some(format!(
                                "Tool '{}' requires explicit user approval, but no interactive approval channel is active",
                                tool_name
                            ));
                        }
                    }

                    // Denied approvals never start the step: no Executing
                    // status, no StepStarted/ToolCalled events, and the step
                    // is not counted as executed/failed tool usage.
                    let was_denied = approval_denied.is_some();
                    let (tool_result, end_time) = if let Some(reason) = approval_denied {
                        step.status = StepStatus::Cancelled;
                        step.error = Some(reason.clone());
                        let et = chrono::Utc::now().timestamp_millis() as u64;
                        step.completed_at_ms = Some(et);
                        (Err(crate::tools::ToolError::PermissionDenied(reason)), et)
                    } else {
                        step.status = StepStatus::Executing;
                        step.started_at_ms = Some(now_ms);

                        let _ = self.event_tx.send(ExecutionEvent::StepStarted {
                            execution_id: self.execution_id.clone(),
                            step_id: step_id.clone(),
                            step_number: turn_count,
                            tool_name: Some(tool_name.clone()),
                            intent: step.intent.clone(),
                            timestamp_ms: now_ms,
                        });

                        let _ = self.event_tx.send(ExecutionEvent::ToolCalled {
                            execution_id: self.execution_id.clone(),
                            step_id: step_id.clone(),
                            tool_name: tool_name.clone(),
                            args_summary: tool_args.to_string(),
                            timestamp_ms: now_ms,
                        });

                        // Execute tool in registry (only if approved or no approval required)
                        crate::approval::record_action_log(&format!(
                            "TOOL_START: exec={} tool={} args={}",
                            self.execution_id,
                            tool_name,
                            crate::utils::truncate_str(&tool_args.to_string(), 160)
                        ));
                        let r = self.tools.execute_approved(&tool_name, tool_args.clone()).await;
                        let et = chrono::Utc::now().timestamp_millis() as u64;
                        (r, et)
                    };

                    let duration_ms = end_time.saturating_sub(step.started_at_ms.unwrap_or(now_ms));

                    if !was_denied {
                        executed_tools_count += 1;
                    }
                    let observation_text = match tool_result {
                        Ok(output) => {
                            last_tool_failed = false;
                            consecutive_failures = 0;
                            let summary = output.summary.clone();
                            step.observation_summary = Some(summary.clone());
                            step.completed_at_ms = Some(end_time);
                            step.status = StepStatus::Success;

                            if let Some(ref_key) = &output.payload_ref {
                                step.payload_ref = Some(ref_key.clone());
                                if let Some(data) = output.full_data {
                                    execution.store_payload(ref_key.clone(), data);
                                }
                            }

                            let _ = self.event_tx.send(ExecutionEvent::ToolCompleted {
                                execution_id: self.execution_id.clone(),
                                step_id: step_id.clone(),
                                tool_name: tool_name.clone(),
                                observation_summary: summary.clone(),
                                payload_ref: output.payload_ref,
                                duration_ms,
                                timestamp_ms: end_time,
                            });

                            let _ = self.event_tx.send(ExecutionEvent::ObservationReceived {
                                execution_id: self.execution_id.clone(),
                                step_id: step_id.clone(),
                                observation: summary.clone(),
                                timestamp_ms: end_time,
                            });

                            let _ = self.event_tx.send(ExecutionEvent::StepCompleted {
                                execution_id: self.execution_id.clone(),
                                step_id: step_id.clone(),
                                step_number: turn_count,
                                observation_summary: Some(summary.clone()),
                                timestamp_ms: end_time,
                            });

                            summary
                        }
                        Err(e) => {
                            if !was_denied {
                                failed_tools_count += 1;
                                consecutive_failures = consecutive_failures.saturating_add(1);
                                last_tool_failed = true;
                            }
                            let err_msg = e.to_string();
                            if consecutive_failures >= 3 {
                                execution.status = ExecutionStatus::Failed;
                                return Err(format!(
                                    "Stopped after 3 consecutive failed attempts: {err_msg}"
                                ));
                            }
                            step.completed_at_ms = Some(end_time);
                            // Denied steps stay Cancelled (not Failed).
                            if !was_denied {
                                step.status = StepStatus::Failed;
                            }
                            step.error = Some(err_msg.clone());

                            let _ = self.event_tx.send(ExecutionEvent::StepFailed {
                                execution_id: self.execution_id.clone(),
                                step_id: step_id.clone(),
                                step_number: turn_count,
                                error: err_msg.clone(),
                                timestamp_ms: end_time,
                            });

                            format!("ERROR: Tool '{}' failed: {}", tool_name, err_msg)
                        }
                    };

                    if pushed_for_approval {
                        if let Some(existing) = execution.steps.iter_mut().find(|s| s.id == step_id) {
                            *existing = step;
                        }
                    } else {
                        execution.steps.push(step);
                    }
                    if let Some(ref active_map) = self.active_executions {
                        let mut active = active_map.write().await;
                        if let Some(e) = active.get_mut(&self.execution_id) {
                            e.steps = execution.steps.clone();
                                    e.sync_payloads_from(execution);
                        }
                    }

                    // Truncate observation to prevent context window exhaustion
                    let truncated_observation = if observation_text.len() > 3000 {
                        let prefix = crate::utils::truncate_str(&observation_text, 3000);
                        format!(
                            "{}... [Truncated {} bytes to preserve context limit]",
                            prefix,
                            observation_text.len() - prefix.len()
                        )
                    } else {
                        observation_text.clone()
                    };

                    let model_observation = if matches!(
                        tool_name.as_str(),
                        "read_file" | "fetch_url" | "web_search" | "deep_research" | "browser_actuate" | "browser_dom_inspect" | "coding_agent" | "mcp_call"
                    ) {
                        crate::tools::coding_agent::wrap_untrusted_data(&tool_name, &truncated_observation)
                    } else {
                        truncated_observation
                    };

                    // Detect repeated identical state across successful actuation steps
                    // (repeated errors are tracked by `consecutive_failures >= 3` above).
                    let obs_hash = fnv1a_hash(&observation_text);
                    let is_act_tool = !last_tool_failed
                        && !matches!(
                            tool_name.as_str(),
                            "read_file" | "list_directory" | "search_files" | "get_active_context" | "list_windows" | "dump_window_accessibility_tree" | "recall" | "list_memories"
                        );
                    if is_act_tool && last_observation_hash == Some(obs_hash) {
                        identical_state_count = identical_state_count.saturating_add(1);
                        if identical_state_count >= 2 {
                            execution.status = ExecutionStatus::Failed;
                            return Err(format!(
                                "Stopped after repeated identical state following '{}' — the desktop state did not change.",
                                tool_name
                            ));
                        }
                    } else {
                        identical_state_count = 0;
                    }
                    last_observation_hash = Some(obs_hash);

                    // FEED OBSERVATION BACK TO MODEL
                    // Keep only the latest screenshot (strip older image_url parts if any)
                    for m in &mut messages {
                        if let Some(arr) = m.get_mut("content").and_then(|c| c.as_array_mut()) {
                            arr.retain(|part| part.get("type").and_then(|t| t.as_str()) != Some("image_url"));
                        }
                    }

                    messages.push(json!({
                        "role": "assistant",
                        "content": format!("Thought: {}\nAction: {}\nAction Input: {}", thought, tool_name, tool_args)
                    }));

                    messages.push(json!({
                        "role": "user",
                        "content": format!("Observation: {}", model_observation)
                    }));

                    // Compact context: system prompt [0] + user goal [1] + short task summary + last 6 messages
                    if messages.len() > 9 {
                        let mut pruned = vec![messages[0].clone(), messages[1].clone()];
                        let summary_steps: Vec<String> = execution
                            .steps
                            .iter()
                            .rev()
                            .take(4)
                            .rev()
                            .filter_map(|s| s.tool_name.as_ref().map(|t| format!("{t}:{:?}", s.status)))
                            .collect();
                        pruned.push(json!({
                            "role": "system",
                            "content": format!("[Task summary: {} recent steps: {}]", execution.steps.len(), summary_steps.join(", "))
                        }));
                        let tail_start = messages.len().saturating_sub(6);
                        pruned.extend_from_slice(&messages[tail_start..]);
                        messages = pruned;
                    }
                }
            }
        }

        if final_answer_str.is_empty() {
            // Max turns without a final answer is an incomplete run, not a
            // success: returning Ok made the runtime mark it Completed.
            return Err(format!(
                "Reached maximum turn limit ({}) for goal: {}. Actions were performed, but no explicit final answer was synthesized.",
                self.max_turns, self.goal
            ));
        }

        // Update plan in execution state
        execution.current_plan = Some(ExecutionPlan {
            version: plan_version,
            goal: self.goal.clone(),
            steps: execution.steps.clone(),
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            replan_reason: None,
        });

        Ok(final_answer_str)
    }

    /// Build concise system prompt for Holo3.1-4B native function calling
    fn build_system_prompt(&self) -> String {
        "You are Dex, a local-first Windows desktop AI assistant powered by Holo3.1-4B.\n\
         You solve the user's request via native function calling and verify every action.\n\n\
         RELIABILITY & BEHAVIOR RULES:\n\
         1. RELIABILITY ORDER: Prefer direct commands/APIs (`launch_app`, `control_hardware_setting`, `read_file`, `execute_terminal`) first, then UI Automation (`find_ui_element`, `ui_automation_actuator`, `dump_window_accessibility_tree`), then browser bridge (`browser_dom_inspect`, `browser_actuate`, `browser_tabs`), then screenshot and click (`vlm_visual_ground` + `computer`) only when semantic methods cannot.\n\
         2. OBSERVE -> ACT -> VERIFY: After every action, verify the target state changed. Stop after 3 consecutive failures or a repeated identical state and explain why.\n\
         3. SCREEN COORDINATES: Visual coordinates are normalized in [0, 1000] relative to the screen.\n\
         4. CODING DELEGATION: Never write project code directly—delegate coding tasks to `coding_agent`.\n\
         5. CONVERSATIONAL QUERIES: If the user asks a general question or greeting that needs no desktop action, answer directly in plain text without calling tools."
            .to_string()
    }
}

/// Convert `ToolDefinition`s into OpenAI `tools` JSON array for `llama-server --jinja`.
pub fn to_openai_tools(defs: &[crate::tools::ToolDefinition]) -> Vec<Value> {
    defs.iter()
        .map(|t| {
            json!({
                "type": "function",
                "function": {
                    "name": t.id,
                    "description": t.description,
                    "parameters": t.input_schema
                }
            })
        })
        .collect()
}

/// Select only the tools relevant to the current goal/step (capped to keep
/// Holo3.1-4B's context tight and tool selection accurate).
pub fn select_scoped_tools(
    goal: &str,
    last_tool: Option<&str>,
    all_tools: &[crate::tools::ToolDefinition],
) -> Vec<crate::tools::ToolDefinition> {
    let g = goal.to_lowercase();
    let mut selected_ids: Vec<&str> = Vec::new();

    let mut push_id = |id: &'static str| {
        if !selected_ids.contains(&id) {
            selected_ids.push(id);
        }
    };

    // Desktop / app / UI interaction
    if g.contains("open") || g.contains("launch") || g.contains("start") || g.contains("app") || g.contains("window") {
        push_id("launch_app");
        push_id("get_active_context");
        push_id("list_windows");
        push_id("focus_window");
        push_id("find_ui_element");
    }
    if g.contains("click") || g.contains("button") || g.contains("screen") || g.contains("type")
        || g.contains("scroll") || g.contains("screenshot") || g.contains("ui") || g.contains("mouse")
    {
        push_id("find_ui_element");
        push_id("ui_automation_actuator");
        push_id("dump_window_accessibility_tree");
        push_id("vlm_visual_ground");
        push_id("computer");
        push_id("get_active_context");
    }
    if g.contains("copy") || g.contains("paste") || g.contains("clipboard") || g.contains("between") || g.contains("switch") {
        push_id("multi_app_orchestrator");
        push_id("get_active_context");
        push_id("focus_window");
        push_id("computer");
    }
    if g.contains("volume") || g.contains("mute") || g.contains("music") || g.contains("spotify")
        || g.contains("media") || g.contains("play") || g.contains("pause") || g.contains("brightness")
    {
        push_id("control_hardware_setting");
        push_id("launch_app");
    }
    if g.contains("file") || g.contains("folder") || g.contains("read") || g.contains("write")
        || g.contains("save") || g.contains("edit") || g.contains("directory")
    {
        push_id("read_file");
        push_id("write_file");
        push_id("list_directory");
    }
    if g.contains("terminal") || g.contains("command") || g.contains("powershell") || g.contains("run")
        || g.contains("git") || g.contains("build") || g.contains("test") || g.contains("script")
    {
        push_id("execute_terminal");
    }
    if g.contains("browser") || g.contains("web") || g.contains("url") || g.contains("search")
        || g.contains("site") || g.contains("page") || g.contains("tab") || g.contains("http")
    {
        push_id("browser_dom_inspect");
        push_id("browser_actuate");
        push_id("browser_tabs");
        push_id("web_search");
        push_id("fetch_url");
    }
    if g.contains("code") || g.contains("implement") || g.contains("refactor") || g.contains("fix bug")
        || g.contains("claude") || g.contains("codex") || g.contains("agy") || g.contains("antigravity")
    {
        push_id("coding_agent");
    }
    if g.contains("remember") || g.contains("memory") || g.contains("forget") || g.contains("recall") {
        push_id("remember");
        push_id("recall");
        push_id("list_memories");
    }
    if g.contains("schedule") || g.contains("remind") || g.contains("every") || g.contains("timer") || g.contains("cron") {
        push_id("scheduler_manage");
    }

    let mut out: Vec<crate::tools::ToolDefinition> = all_tools
        .iter()
        .filter(|t| {
            selected_ids.iter().any(|&id| id == t.id)
                || last_tool == Some(t.id.as_str())
                || (t.id == "mcp_call" && g.contains("mcp"))
        })
        .cloned()
        .collect();

    // If nothing matched (e.g. generic/ambiguous task), provide a compact core set
    if out.is_empty() && !is_pure_conversational_prompt(&g) {
        let core = [
            "get_active_context",
            "launch_app",
            "find_ui_element",
            "computer",
            "read_file",
            "execute_terminal",
            "recall",
        ];
        out = all_tools
            .iter()
            .filter(|t| core.contains(&t.id.as_str()))
            .cloned()
            .collect();
    }

    out.truncate(12);
    out
}

fn fnv1a_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn is_pure_conversational_prompt(g: &str) -> bool {
    let trimmed = g.trim();
    matches!(trimmed, "hi" | "hello" | "hey" | "thanks" | "thank you")
        || trimmed.starts_with("explain ")
        || trimmed.starts_with("what is ")
        || trimmed.starts_with("who is ")
}

/// ReAct-path plan gate: with `require_plan_approval` on, the FIRST tool
/// call of a run must pass through the existing approval parking (there
/// is no upfront plan to approve in the ReAct loop). Pure decision,
/// unit-tested; `executed_tools_count` counts attempted tools (blocked
/// attempts included), so the gate fires exactly once per run.
fn plan_gate_first_action(require_plan_approval: bool, executed_tools_count: usize) -> bool {
    require_plan_approval && executed_tools_count == 0
}

/// Parse LLM output into an AgentDecision, handling JSON, code fences, and text ReAct fallback
pub fn parse_agent_decision(raw: &str) -> AgentDecision {
    let trimmed = raw.trim();

    // 1. Try JSON parsing directly or after stripping markdown fences
    let json_candidate = if trimmed.starts_with("```") {
        let lines: Vec<&str> = trimmed.lines().collect();
        if lines.len() >= 3 {
            lines[1..lines.len() - 1].join("\n")
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };

    // Extract the first balanced JSON object (first '{' to its matching
    // '}'). The previous first-'{'..last-'}' span swallowed trailing prose
    // braces and made valid tool JSON unparseable.
    let candidate: &str = match json_candidate.find('{') {
        Some(start) => {
            let mut depth: i32 = 0;
            let mut in_str = false;
            let mut escaped = false;
            let mut end: Option<usize> = None;
            for (off, c) in json_candidate[start..].char_indices() {
                if in_str {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        in_str = false;
                    }
                    continue;
                }
                match c {
                    '"' => in_str = true,
                    '{' | '[' => depth += 1,
                    '}' | ']' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(start + off + c.len_utf8());
                            break;
                        }
                    }
                    _ => {}
                }
            }
            match end {
                Some(e) => &json_candidate[start..e],
                None => &json_candidate[start..],
            }
        }
        None => json_candidate.as_str(),
    };

    if let Ok(v) = serde_json::from_str::<Value>(candidate) {
        if let Some(final_ans) = v.get("final_answer").and_then(|a| a.as_str()) {
            let thought = v.get("thought").and_then(|t| t.as_str()).unwrap_or("Goal achieved").to_string();
            return AgentDecision::FinalAnswer {
                thought,
                text: final_ans.to_string(),
            };
        }

        if let Some(action) = v.get("action").or_else(|| v.get("tool_name")).and_then(|a| a.as_str()) {
            if action == "final_answer" {
                let ans = v.get("action_input")
                    .and_then(|i| i.as_str().or_else(|| i.get("text").and_then(|t| t.as_str())))
                    .unwrap_or(trimmed);
                return AgentDecision::FinalAnswer {
                    thought: v.get("thought").and_then(|t| t.as_str()).unwrap_or("").to_string(),
                    text: ans.to_string(),
                };
            }

            let thought = v.get("thought").and_then(|t| t.as_str()).unwrap_or("").to_string();
            let args = v.get("action_input")
                .or_else(|| v.get("tool_args"))
                .cloned()
                .unwrap_or(json!({}));

            return AgentDecision::ToolCall {
                thought,
                tool_name: action.to_string(),
                tool_args: args,
            };
        }
    }

    // JSON-shaped but unparseable: report InvalidFormat so the loop can
    // feed a correction back. Falling through to plain-text FinalAnswer
    // silently "completed" goals whose tool call never parsed or ran.
    let looks_like_decision_json = candidate.contains("\"action\"")
        || candidate.contains("\"tool_name\"")
        || candidate.contains("\"final_answer\"");
    if looks_like_decision_json {
        return AgentDecision::InvalidFormat {
            thought: "Malformed JSON decision".to_string(),
            text: candidate.to_string(),
        };
    }

    // 2. Fallback ReAct text parsing:
    // Thought: ...
    // Action: ...
    // Action Input: ...
    // Final Answer: ...
    // NOTE: marker search must run on the original string via the
    // boundary-safe finder — indices taken from a lowercased copy panic
    // on length-changing lowercase mappings (İ, Kelvin sign, …).
    if let Some((idx, marker_end)) = crate::utils::find_case_insensitive(trimmed, "final answer:") {
        let thought = if idx > 0 {
            trimmed[..idx].trim().trim_start_matches("Thought:").trim().to_string()
        } else {
            "Final answer reached".to_string()
        };
        let answer = trimmed[marker_end..].trim().to_string();
        return AgentDecision::FinalAnswer {
            thought,
            text: answer,
        };
    }

    if let Some((action_idx, action_end)) = crate::utils::find_case_insensitive(trimmed, "action:") {
        let thought = trimmed[..action_idx].trim().trim_start_matches("Thought:").trim().to_string();
        let rest = &trimmed[action_end..].trim();

        let (tool_name, args_str) = if let Some((input_idx, input_end)) =
            crate::utils::find_case_insensitive(rest, "action input:")
        {
            let name = rest[..input_idx].trim();
            let input = rest[input_end..].trim();
            (name, input)
        } else {
            (*rest, "{}")
        };

        let args = serde_json::from_str::<Value>(args_str).unwrap_or(json!({}));
        return AgentDecision::ToolCall {
            thought,
            tool_name: tool_name.to_string(),
            tool_args: args,
        };
    }

    // Pure conversational text fallback
    AgentDecision::FinalAnswer {
        thought: "Conversational answer".to_string(),
        text: trimmed.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_gate_fires_only_on_first_tool_call_when_enabled() {
        assert!(plan_gate_first_action(true, 0));
        assert!(!plan_gate_first_action(true, 1));
        assert!(!plan_gate_first_action(true, 15));
        assert!(!plan_gate_first_action(false, 0));
    }

    #[test]
    fn test_parse_json_tool_call() {
        let raw = r#"{
            "thought": "I need to search for news",
            "action": "web_search",
            "action_input": { "query": "space exploration" }
        }"#;
        let decision = parse_agent_decision(raw);
        match decision {
            AgentDecision::ToolCall { thought, tool_name, tool_args } => {
                assert_eq!(tool_name, "web_search");
                assert_eq!(thought, "I need to search for news");
                assert_eq!(tool_args["query"], "space exploration");
            }
            _ => panic!("Expected ToolCall"),
        }
    }

    #[test]
    fn test_parse_json_final_answer() {
        let raw = r#"{
            "thought": "I have all the facts from web search",
            "final_answer": "SpaceX launched Starship successfully."
        }"#;
        let decision = parse_agent_decision(raw);
        match decision {
            AgentDecision::FinalAnswer { thought, text } => {
                assert_eq!(thought, "I have all the facts from web search");
                assert_eq!(text, "SpaceX launched Starship successfully.");
            }
            _ => panic!("Expected FinalAnswer"),
        }
    }

    #[test]
    fn test_loop_detector() {
        let mut detector = ToolLoopDetector::new(2);
        let args = json!({ "query": "test" });
        assert!(!detector.record_and_check("web_search", &args));
        assert!(!detector.record_and_check("web_search", &args));
        // 3rd time matches threshold
        assert!(detector.record_and_check("web_search", &args));
    }

    struct CountingTool {
        id: &'static str,
        should_fail: bool,
    }

    #[async_trait::async_trait]
    impl crate::tools::registry::Tool for CountingTool {
        fn id(&self) -> &'static str {
            self.id
        }
        fn name(&self) -> &'static str {
            self.id
        }
        fn description(&self) -> &'static str {
            "Fake test tool"
        }
        fn category(&self) -> crate::tools::registry::ToolCategory {
            crate::tools::registry::ToolCategory::System
        }
        fn input_schema(&self) -> Value {
            json!({
                "type": "object",
                "properties": { "seq": { "type": "integer" } }
            })
        }
        async fn execute(&self, args: Value) -> Result<crate::tools::registry::ToolOutput, crate::tools::registry::ToolError> {
            if self.should_fail {
                Err(crate::tools::registry::ToolError::ExecutionFailed("simulated failure".into()))
            } else {
                Ok(crate::tools::registry::ToolOutput::text(format!("ok: {args}")))
            }
        }
    }

    async fn spawn_scripted_model_server(responses: Vec<Value>) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let queue = Arc::new(tokio::sync::Mutex::new(std::collections::VecDeque::from(responses)));
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { break };
                let mut buf = [0u8; 16384];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 { continue; }
                let next = queue
                    .lock()
                    .await
                    .pop_front()
                    .unwrap_or_else(|| json!({ "choices": [{ "message": { "content": "done" } }] }));
                let body = next.to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });
        format!("http://{addr}/v1")
    }

    #[tokio::test]
    async fn agent_loop_runs_tool_and_finalizes_against_fake_model_server() {
        let base_url = spawn_scripted_model_server(vec![
            json!({
                "choices": [{
                    "message": {
                        "content": "",
                        "tool_calls": [{
                            "id": "call_1",
                            "type": "function",
                            "function": { "name": "get_system_stats", "arguments": "{\"seq\":1}" }
                        }]
                    }
                }]
            }),
            json!({
                "choices": [{
                    "message": { "content": "Verified result: ok." }
                }]
            }),
        ]).await;

        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(CountingTool { id: "get_system_stats", should_fail: false }));
        let (tx, _rx) = tokio::sync::broadcast::channel(32);
        let llm = LlmClient::new("llama-server".into(), "Holo3.1-4B".into(), String::new(), base_url);
        let mut exec = Execution::new("exec_fake_ok".into(), "Run get_system_stats".into());
        let loop_runner = AgentTurnLoop::new(exec.id.clone(), exec.goal.clone(), Arc::new(registry), llm, tx);
        let ans = loop_runner.run(&mut exec).await.unwrap();
        assert!(ans.contains("Verified result: ok."), "unexpected answer: {ans}");
        assert!(exec.steps.iter().any(|s| s.tool_name.as_deref() == Some("get_system_stats") && s.status == StepStatus::Success));
    }

    #[tokio::test]
    async fn agent_loop_stops_after_three_consecutive_failures() {
        let base_url = spawn_scripted_model_server(vec![
            json!({ "choices": [{ "message": { "content": "", "tool_calls": [{ "id": "c1", "type": "function", "function": { "name": "get_system_stats", "arguments": "{\"seq\":1}" } }] } }] }),
            json!({ "choices": [{ "message": { "content": "", "tool_calls": [{ "id": "c2", "type": "function", "function": { "name": "get_system_stats", "arguments": "{\"seq\":2}" } }] } }] }),
            json!({ "choices": [{ "message": { "content": "", "tool_calls": [{ "id": "c3", "type": "function", "function": { "name": "get_system_stats", "arguments": "{\"seq\":3}" } }] } }] }),
        ]).await;

        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(CountingTool { id: "get_system_stats", should_fail: true }));
        let (tx, _rx) = tokio::sync::broadcast::channel(32);
        let llm = LlmClient::new("llama-server".into(), "Holo3.1-4B".into(), String::new(), base_url);
        let mut exec = Execution::new("exec_fake_fail".into(), "Trigger failures".into());
        let loop_runner = AgentTurnLoop::new(exec.id.clone(), exec.goal.clone(), Arc::new(registry), llm, tx);
        let err = loop_runner.run(&mut exec).await.unwrap_err();
        assert!(err.contains("3 consecutive failed attempts"), "unexpected err: {err}");
        assert_eq!(exec.status, ExecutionStatus::Failed);
    }
}
