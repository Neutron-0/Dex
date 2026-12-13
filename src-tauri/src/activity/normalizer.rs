//! Activity Normalizer
//!
//! Pure, deterministic mapper that converts raw ExecutionEvents into
//! normalized ActivityItems. Intermediate progress, token streams, and heartbeats produce None.

use super::types::{ActivityCorrelation, ActivityItem, ActivitySeverity, ActivitySource, ActivityStatus};
use crate::engine::ExecutionEvent;

pub struct ActivityNormalizer;

impl ActivityNormalizer {
    /// Normalize an ExecutionEvent into an ActivityItem if it represents a meaningful user milestone.
    pub fn normalize_execution_event(event: &ExecutionEvent) -> Option<ActivityItem> {
        let mut item = Self::normalize_inner(event)?;
        // Bound persisted/emitted text: goals, final answers, and tool
        // observations can be arbitrarily long, and the timeline store
        // persists every item to disk (500 retained).
        item.title = crate::utils::truncate_str(&item.title, 200).to_string();
        item.summary = crate::utils::truncate_str(&item.summary, 500).to_string();
        Some(item)
    }

    fn normalize_inner(event: &ExecutionEvent) -> Option<ActivityItem> {
        match event {
            ExecutionEvent::ExecutionStarted {
                execution_id,
                goal,
                timestamp_ms,
            } => Some(ActivityItem {
                id: format!("act_start_{execution_id}"),
                timestamp_ms: *timestamp_ms,
                source: ActivitySource::DexExecution,
                title: format!("Task Started: {goal}"),
                summary: format!("Dex initiated execution for: {goal}"),
                severity: ActivitySeverity::Info,
                status: ActivityStatus::Started,
                correlation: ActivityCorrelation {
                    execution_id: Some(execution_id.clone()),
                    step_id: None,
                    tool_call_id: None,
                    session_id: None,
                },
                occurrences: 1,
            }),

            ExecutionEvent::ExecutionCompleted {
                execution_id,
                final_answer,
                timestamp_ms,
                ..
            } => Some(ActivityItem {
                id: format!("act_done_{execution_id}"),
                timestamp_ms: *timestamp_ms,
                source: ActivitySource::DexExecution,
                title: "Task Completed".to_string(),
                summary: final_answer.clone(),
                severity: ActivitySeverity::Success,
                status: ActivityStatus::Completed,
                correlation: ActivityCorrelation {
                    execution_id: Some(execution_id.clone()),
                    step_id: None,
                    tool_call_id: None,
                    session_id: None,
                },
                occurrences: 1,
            }),

            ExecutionEvent::ExecutionFailed {
                execution_id,
                error,
                timestamp_ms,
            } => Some(ActivityItem {
                id: format!("act_fail_{execution_id}"),
                timestamp_ms: *timestamp_ms,
                source: ActivitySource::DexExecution,
                title: "Task Failed".to_string(),
                summary: error.clone(),
                severity: ActivitySeverity::Error,
                status: ActivityStatus::Failed,
                correlation: ActivityCorrelation {
                    execution_id: Some(execution_id.clone()),
                    step_id: None,
                    tool_call_id: None,
                    session_id: None,
                },
                occurrences: 1,
            }),

            ExecutionEvent::ApprovalRequested {
                execution_id,
                step_id,
                tool_name,
                description,
                timestamp_ms,
                ..
            } => Some(ActivityItem {
                id: format!("act_appr_{execution_id}_{step_id}"),
                timestamp_ms: *timestamp_ms,
                source: ActivitySource::DexExecution,
                title: format!("Approval Required: {tool_name}"),
                summary: description.clone(),
                severity: ActivitySeverity::Warning,
                status: ActivityStatus::WaitingApproval,
                correlation: ActivityCorrelation {
                    execution_id: Some(execution_id.clone()),
                    step_id: Some(step_id.clone()),
                    tool_call_id: None,
                    session_id: None,
                },
                occurrences: 1,
            }),

            ExecutionEvent::ExecutionCancelled {
                execution_id,
                timestamp_ms,
            } => Some(ActivityItem {
                id: format!("act_cancel_{execution_id}"),
                timestamp_ms: *timestamp_ms,
                source: ActivitySource::DexExecution,
                title: "Task Cancelled".to_string(),
                summary: "Execution was cancelled by user.".to_string(),
                severity: ActivitySeverity::Info,
                status: ActivityStatus::Cancelled,
                correlation: ActivityCorrelation {
                    execution_id: Some(execution_id.clone()),
                    step_id: None,
                    tool_call_id: None,
                    session_id: None,
                },
                occurrences: 1,
            }),

            // Meaningful Tool Milestones
            ExecutionEvent::ToolCompleted {
                execution_id,
                step_id,
                tool_name,
                observation_summary,
                timestamp_ms,
                ..
            } => {
                // Filter: Only surface significant milestones (e.g. screenshots, writes, window actions)
                if Self::is_milestone_tool(tool_name) {
                    Some(ActivityItem {
                        id: format!("act_tool_{execution_id}_{step_id}"),
                        timestamp_ms: *timestamp_ms,
                        source: ActivitySource::DexExecution,
                        title: format!("Milestone: {tool_name}"),
                        summary: observation_summary.clone(),
                        severity: ActivitySeverity::Info,
                        status: ActivityStatus::Progress,
                        correlation: ActivityCorrelation {
                            execution_id: Some(execution_id.clone()),
                            step_id: Some(step_id.clone()),
                            tool_call_id: None,
                            session_id: None,
                        },
                        occurrences: 1,
                    })
                } else {
                    None
                }
            }

            // Suppress intermediate execution internal events
            ExecutionEvent::PlanCreated { .. }
            | ExecutionEvent::PlanUpdated { .. }
            | ExecutionEvent::StepStarted { .. }
            | ExecutionEvent::ToolCalled { .. }
            | ExecutionEvent::ToolProgress { .. }
            | ExecutionEvent::ObservationReceived { .. }
            | ExecutionEvent::DecisionMade { .. }
            | ExecutionEvent::ApprovalResolved { .. }
            | ExecutionEvent::StepCompleted { .. }
            | ExecutionEvent::StepFailed { .. }
            | ExecutionEvent::ExecutionPaused { .. }
            | ExecutionEvent::ExecutionResumed { .. } => None,
        }
    }

    fn is_milestone_tool(tool_name: &str) -> bool {
        matches!(
            tool_name,
            "take_screenshot"
                | "take_region_screenshot"
                | "write_file"
                | "focus_window"
                | "remember"
        )
    }
}
