//! Step Executor
//!
//! Executes steps asynchronously, invokes tools, and collects observations.
//! Approval gating lives in the runtime loop (WaitingApproval parking) and
//! the planner (effective approval computation); as defense in depth this
//! executor refuses to run a step that is still marked WaitingApproval or
//! was Cancelled (denied), even if a caller bypasses the loop's checks.

use super::events::ExecutionEvent;
use super::state::{Execution, StepStatus};
use crate::tools::ToolRegistry;
use tokio::sync::broadcast::Sender;

pub struct Executor;

/// Mirror the finished step into `current_plan.steps` so the plan snapshot
/// never diverges from authoritative `steps` (stale plan snapshots caused
/// replan to replay already-succeeded steps).
fn sync_plan_step(execution: &mut Execution, step_idx: usize) {
    let Some(authoritative) = execution.steps.get(step_idx).cloned() else {
        return;
    };
    if let Some(plan) = execution.current_plan.as_mut() {
        if let Some(plan_step) = plan.steps.get_mut(step_idx) {
            *plan_step = authoritative;
        }
    }
}

impl Default for Executor {
    fn default() -> Self {
        Self::new()
    }
}

impl Executor {
    pub fn new() -> Self {
        Self
    }

    /// Execute one plan step, broadcasting live events and updating execution state.
    pub async fn execute_step(
        &self,
        execution: &mut Execution,
        step_idx: usize,
        tools: &ToolRegistry,
        event_tx: &Sender<ExecutionEvent>,
    ) -> Result<String, String> {
        // Re-evaluate approval + dependencies at dispatch time (immutable
        // snapshot first; `step` below is a &mut into the same vec). Stored
        // flags are planner claims, not authority: a step can be Pending
        // with requires_approval=true (forged/stale) or flag=false while
        // autonomy demands approval (offline-planner bug). Approval is
        // proven only by the approved_at_ms record written by approve_step.
        {
            let snap = execution
                .steps
                .get(step_idx)
                .ok_or_else(|| "Invalid step index".to_string())?;
            let deps_ok = snap.dependencies.iter().all(|d| {
                execution
                    .steps
                    .iter()
                    .find(|s| s.id == d.prerequisite_step_id)
                    .map(|s| s.status == StepStatus::Success)
                    .unwrap_or(false)
            });
            if !deps_ok {
                return Err(format!(
                    "Refusing to execute step {}: prerequisite step did not succeed",
                    snap.step_number
                ));
            }
            if let Some(tool_id) = snap.tool_name.clone() {
                let args = snap.tool_arguments.clone().unwrap_or(serde_json::Value::Null);
                let (_tier, decision) =
                    crate::computer_use::AutonomyPolicy::current().evaluate_tool(&tool_id, &args);
                match decision {
                    crate::computer_use::AutonomyDecision::Block { reason } => {
                        return Err(format!(
                            "Refusing to execute step {}: blocked by autonomy policy ({reason})",
                            snap.step_number
                        ));
                    }
                    crate::computer_use::AutonomyDecision::RequireApproval { .. }
                        if snap.approved_at_ms.is_none() =>
                    {
                        return Err(format!(
                            "Refusing to execute step {}: approval required but no approval record (approval gate)",
                            snap.step_number
                        ));
                    }
                    _ => {}
                }
                if snap.requires_approval && snap.approved_at_ms.is_none() {
                    // Status Pending + requires approval + no record can
                    // only arise from a bypassed/stale plan.
                    return Err(format!(
                        "Refusing to execute step {}: marked requires_approval without an approval record",
                        snap.step_number
                    ));
                }
                // The tool's own approval declaration is authoritative too.
                // The stored flag is a planner claim: a forged or stale plan
                // can carry `requires_approval: false` for a tool that
                // declares its effect approval-gated (desktop input, browser
                // actuation, file writes). Re-check the declaration at
                // dispatch time so only a real user decision can unlock it.
                let tool_requires_approval = tools
                    .get(&tool_id)
                    .map(|t| t.requires_approval(&args))
                    .unwrap_or(false);
                if tool_requires_approval && snap.approved_at_ms.is_none() {
                    return Err(format!(
                        "Refusing to execute step {}: tool '{tool_id}' requires approval but no approval record exists",
                        snap.step_number
                    ));
                }
            }
        }

        let step = execution.steps.get_mut(step_idx).ok_or_else(|| "Invalid step index".to_string())?;

        // Defense in depth: never execute an unapproved or denied step,
        // even if a caller bypasses the runtime loop's parking checks.
        if matches!(step.status, StepStatus::WaitingApproval | StepStatus::Cancelled) {
            return Err(format!(
                "Refusing to execute step {} in state {:?} (approval gate)",
                step.step_number, step.status
            ));
        }

        // Mark started
        let start_time = chrono::Utc::now().timestamp_millis() as u64;
        step.started_at_ms = Some(start_time);
        step.status = StepStatus::Executing;
        let step_id = step.id.clone();
        let step_number = step.step_number;
        let tool_name = step.tool_name.clone();
        let intent = step.intent.clone();

        let _ = event_tx.send(ExecutionEvent::StepStarted {
            execution_id: execution.id.clone(),
            step_id: step_id.clone(),
            step_number,
            tool_name: tool_name.clone(),
            intent,
            timestamp_ms: start_time,
        });

        // If step has a tool call
        if let Some(tool_id) = tool_name {
            let args = step.tool_arguments.clone().unwrap_or(serde_json::Value::Null);
            let args_summary = args.to_string();

            let _ = event_tx.send(ExecutionEvent::ToolCalled {
                execution_id: execution.id.clone(),
                step_id: step_id.clone(),
                tool_name: tool_id.clone(),
                args_summary,
                timestamp_ms: chrono::Utc::now().timestamp_millis() as u64,
            });

            // Execute tool in registry
            // The approval record was verified above; dispatch through the
            // approved path so the registry does not re-demand approval for a
            // step the user already authorised.
            let tool_res = tools.execute_approved(&tool_id, args).await;
            let end_time = chrono::Utc::now().timestamp_millis() as u64;
            let duration_ms = end_time.saturating_sub(start_time);

            match tool_res {
                Ok(output) => {
                    let summary = output.summary.clone();
                    step.observation_summary = Some(summary.clone());
                    step.completed_at_ms = Some(end_time);
                    step.status = StepStatus::Success;

                    // If full data exists or payload ref, store in payload store
                    if let Some(ref_key) = &output.payload_ref {
                        step.payload_ref = Some(ref_key.clone());
                        if let Some(data) = output.full_data {
                            execution.store_payload(ref_key.clone(), data);
                        }
                    }

                    let _ = event_tx.send(ExecutionEvent::ToolCompleted {
                        execution_id: execution.id.clone(),
                        step_id: step_id.clone(),
                        tool_name: tool_id,
                        observation_summary: summary.clone(),
                        payload_ref: output.payload_ref,
                        duration_ms,
                        timestamp_ms: end_time,
                    });

                    let _ = event_tx.send(ExecutionEvent::ObservationReceived {
                        execution_id: execution.id.clone(),
                        step_id: step_id.clone(),
                        observation: summary.clone(),
                        timestamp_ms: end_time,
                    });

                    let _ = event_tx.send(ExecutionEvent::StepCompleted {
                        execution_id: execution.id.clone(),
                        step_id,
                        step_number,
                        observation_summary: Some(summary.clone()),
                        timestamp_ms: end_time,
                    });

                    sync_plan_step(execution, step_idx);
                    Ok(summary)
                }
                Err(e) => {
                    let err_msg = e.to_string();
                    step.completed_at_ms = Some(end_time);
                    step.status = StepStatus::Failed;
                    step.error = Some(err_msg.clone());

                    let _ = event_tx.send(ExecutionEvent::StepFailed {
                        execution_id: execution.id.clone(),
                        step_id,
                        step_number,
                        error: err_msg.clone(),
                        timestamp_ms: end_time,
                    });

                    sync_plan_step(execution, step_idx);
                    Err(err_msg)
                }
            }
        } else {
            // Reasoning or synthesis step (no tool)
            let end_time = chrono::Utc::now().timestamp_millis() as u64;
            step.completed_at_ms = Some(end_time);
            step.status = StepStatus::Success;
            let summary = format!("Completed reasoning for: {}", step.intent);
            step.observation_summary = Some(summary.clone());

            let _ = event_tx.send(ExecutionEvent::StepCompleted {
                execution_id: execution.id.clone(),
                step_id,
                step_number,
                observation_summary: Some(summary.clone()),
                timestamp_ms: end_time,
            });

            sync_plan_step(execution, step_idx);
            Ok(summary)
        }
    }

    /// Dry-run simulation of one step: emits the same started/completed
    /// event shape as real execution and records a would-be-action summary,
    /// but never touches a tool. Deliberately takes no `ToolRegistry`
    /// parameter so dispatch is structurally impossible on this path.
    pub fn simulate_step(
        &self,
        execution: &mut Execution,
        step_idx: usize,
        event_tx: &Sender<ExecutionEvent>,
    ) -> Result<String, String> {
        let (step_id, step_number, intent, tool_name, args_preview) = {
            let step = execution
                .steps
                .get(step_idx)
                .ok_or_else(|| "Invalid step index".to_string())?;
            let raw_args = step
                .tool_arguments
                .clone()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "{}".to_string());
            // Preview only: sanitize secrets and bound the length so the
            // dry-run transcript cannot leak full credential payloads.
            let sanitized = crate::privacy::PrivacyGate::shared().sanitize_text(&raw_args);
            let preview: String = sanitized.chars().take(300).collect();
            (
                step.id.clone(),
                step.step_number,
                step.intent.clone(),
                step.tool_name.clone(),
                preview,
            )
        };

        let start_time = chrono::Utc::now().timestamp_millis() as u64;
        let _ = event_tx.send(ExecutionEvent::StepStarted {
            execution_id: execution.id.clone(),
            step_id: step_id.clone(),
            step_number,
            tool_name: tool_name.clone(),
            intent: intent.clone(),
            timestamp_ms: start_time,
        });

        if let Some(tool_id) = &tool_name {
            let _ = event_tx.send(ExecutionEvent::ToolCalled {
                execution_id: execution.id.clone(),
                step_id: step_id.clone(),
                tool_name: tool_id.clone(),
                args_summary: args_preview.clone(),
                timestamp_ms: start_time,
            });
        }

        let summary = match &tool_name {
            Some(tool_id) => format!(
                "DRY RUN — would execute {} with args {} (intent: {})",
                tool_id, args_preview, intent
            ),
            None => format!("DRY RUN — reasoning step, no tool would run (intent: {intent})"),
        };

        let end_time = chrono::Utc::now().timestamp_millis() as u64;
        if let Some(step) = execution.steps.get_mut(step_idx) {
            step.started_at_ms = Some(start_time);
            step.completed_at_ms = Some(end_time);
            step.status = StepStatus::Success;
            step.observation_summary = Some(summary.clone());
        }
        let _ = event_tx.send(ExecutionEvent::StepCompleted {
            execution_id: execution.id.clone(),
            step_id,
            step_number,
            observation_summary: Some(summary.clone()),
            timestamp_ms: end_time,
        });
        sync_plan_step(execution, step_idx);
        Ok(summary)
    }
}
