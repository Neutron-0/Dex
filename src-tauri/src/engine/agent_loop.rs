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

        let settings = crate::state::settings::load_settings();
        let laya_engine = crate::engine::LayaEngine::new(
            &settings.laya_endpoint,
            settings.laya_enabled,
            settings.laya_confidence_threshold,
        );
        let intensity = crate::engine::llm::evaluate_intensity_with_laya(&self.goal, &laya_engine).await;

        let mut turn_count = 0;
        let mut final_answer_str = String::new();
        let mut executed_tools_count = 0usize;
        let mut failed_tools_count = 0usize;
        let mut last_tool_failed = false;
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

            // Call LLM with the full conversation history
            let llm_output = match self.llm.complete_messages_with_intensity(&messages, intensity).await {
                Ok(out) => out,
                Err(e) => {
                    let friendly_err = if e.contains("401") || e.to_lowercase().contains("invalid api key") || e.to_lowercase().contains("unauthorized") {
                        format!("Authentication failed with {} (401 Unauthorized). Please verify your API key in Settings.", self.llm.provider)
                    } else if e.contains("429") || e.to_lowercase().contains("rate limit") {
                        format!("Rate limit reached for {} (429 Too Many Requests). Please wait a moment or switch models in Settings.", self.llm.provider)
                    } else {
                        format!("AI provider request failed at turn {}: {}", turn_count, e)
                    };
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

            // Parse model decision
            let decision = parse_agent_decision(&llm_output);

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
                            let _ = self.event_tx.send(ExecutionEvent::ApprovalRequested {
                                execution_id: self.execution_id.clone(),
                                step_id: step_id.clone(),
                                tool_name: tool_name.clone(),
                                description: format!("Agent requests permission to run '{}'", tool_name),
                                args_json,
                                timestamp_ms: now_ms,
                            });

                            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(300);
                            loop {
                                if tokio::time::Instant::now() >= deadline {
                                    approval_denied = Some("Approval request timed out after 300s".to_string());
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
                                        // Execution cancelled
                                        execution.status = ExecutionStatus::Cancelled;
                                        return Err("Execution cancelled while waiting for approval".to_string());
                                    }
                                    Some(None) => {
                                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                                    }
                                }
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
                                last_tool_failed = true;
                            }
                            let err_msg = e.to_string();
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

                    // FEED OBSERVATION BACK TO MODEL
                    // We append the assistant's previous call and the user/system observation
                    messages.push(json!({
                        "role": "assistant",
                        "content": format!("Thought: {}\nAction: {}\nAction Input: {}", thought, tool_name, tool_args)
                    }));

                    messages.push(json!({
                        "role": "user",
                        "content": format!("Observation: {}", truncated_observation)
                    }));

                    // Sliding window context management: keep system prompt [0] + user goal [1] + summary marker + last 8 turns
                    if messages.len() > 12 {
                        let mut pruned = vec![messages[0].clone(), messages[1].clone()];
                        pruned.push(json!({
                            "role": "system",
                            "content": "[Context pruned: previous turns condensed to preserve context window]"
                        }));
                        let tail_start = messages.len().saturating_sub(8);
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

    /// Build comprehensive system prompt with all registered tools and their exact argument schemas
    fn build_system_prompt(&self) -> String {
        let tools_list = self.tools.list_definitions();
        let mut tools_desc = String::new();
        for t in &tools_list {
            let schema_str = serde_json::to_string(&t.input_schema).unwrap_or_else(|_| "{}".to_string());
            tools_desc.push_str(&format!("- {}: {}\n  Parameters: {}\n", t.id, t.description, schema_str));
        }

        format!(
            "You are Dex, an autonomous ambient desktop AI assistant on Windows with direct OS and desktop actuation capabilities.\n\
             You solve the user's request through a dynamic, iterative Reason + Act (ReAct) turn loop.\n\n\
             AVAILABLE TOOLS AND SCHEMAS:\n{}\n\n\
             DECISION FORMAT RULES:\n\
             On each turn, you MUST output a valid JSON object with NO surrounding markdown or backticks (or a clean ```json block).\n\
             To call a tool, respond with:\n\
             {{\n\
               \"thought\": \"your step-by-step reasoning on what to do next based on observations\",\n\
               \"action\": \"tool_name\",\n\
               \"action_input\": {{ \"exact_parameter_name\": \"value\" }}\n\
             }}\n\n\
             When you have achieved the goal, gathered enough information, or completed all requested actions, respond with:\n\
             {{\n\
               \"thought\": \"why the goal is now achieved\",\n\
               \"final_answer\": \"your direct, comprehensive, helpful answer to the user confirming actions or summarizing findings\"\n\
             }}\n\n\
             CRITICAL BEHAVIOR RULES:\n\
             1. DIRECT OS COMMANDS: When the user asks to open an app (e.g. 'open Spotify', 'launch VS Code'), immediately call 'launch_app' with {{\"app_name\": \"Spotify\"}}. Once the tool succeeds, confirm the action in 'final_answer' (e.g. 'I launched Spotify.'). NEVER say you cannot open an app if the tool reported success!\n\
             2. DESKTOP MEDIA & HARDWARE: To play/pause music, use 'control_hardware_setting' with {{\"action\": \"media_play_pause\"}}. To adjust volume, use 'control_hardware_setting' with 'volume_up', 'volume_down', or 'volume_mute'. Never search the web for local playback.\n\
             3. VISUAL SCREEN PERCEPTION: To locate specific buttons or text visually on screen (e.g. 'play button', 'search box'), call 'vlm_visual_ground' with {{\"target_description\": \"...\"}} or 'computer' with {{\"action\": \"screenshot\"}}. Use the returned coordinates to click using 'computer' with {{\"action\": \"left_click\", \"coordinate\": [x, y]}}.\n\
             4. WEB SEARCH & RESEARCH: ONLY use 'web_search' or 'deep_research' when the user explicitly asks to look up information online or research a topic. NEVER use web search to perform local desktop actions.\n\
             5. MULTI-APP ORCHESTRATION: To shuttle between Antigravity, ChatGPT, Spotify, and VS Code, use 'multi_app_orchestrator' with 'switch_app', 'copy_selection', or 'paste_text'.\n\
             6. CONVERSATIONAL VS OS ACTUATION: If the user is asking a general question, coding question, explanation, greeting, or fact query (e.g. 'explain async in Rust', 'write a python snippet', 'who created Linux', 'hello'), immediately provide your complete, detailed Markdown response in 'final_answer' on turn 1! Do NOT call tools or search the web unless explicitly requested. If the user gives a desktop command, execute the relevant tool first.",
            tools_desc
        )
    }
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
}
