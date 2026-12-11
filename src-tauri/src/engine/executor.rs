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
            let tool_res = tools.execute(&tool_id, args).await;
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

            Ok(summary)
        }
    }
}
