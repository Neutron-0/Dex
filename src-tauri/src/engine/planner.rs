//! ReAct Intent Planner & Re-planner
//!
//! Decomposes user goals into versioned execution plans, tool calls, and step dependencies.
//! Supports both deterministic zero-latency local routing and LLM multi-step generation.

use super::state::{ExecutionPlan, ExecutionStep, StepStatus};
use crate::tools::ToolRegistry;
use serde_json::json;

pub struct Planner;

impl Planner {
    pub fn new() -> Self {
        Self
    }

    /// Create an initial plan (Plan v1) for the given user goal.
    pub async fn create_plan(
        &self,
        goal: &str,
        _tools: &ToolRegistry,
    ) -> ExecutionPlan {
        let trimmed = goal.trim().to_lowercase();
        let plan_version = 1;
        let mut steps = Vec::new();

        // 1. Check for immediate zero-latency deterministic actions
        if trimmed.contains("memory") || trimmed.contains("cpu") || trimmed.contains("system stat") || trimmed.contains("battery") {
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                "Inspect system hardware and resource usage".to_string(),
                "Querying Win32 kernel metrics for CPU, RAM, and battery state.".to_string(),
                Some("get_system_stats".to_string()),
                Some(json!({})),
                false,
            ));
        } else if trimmed.contains("screenshot") || trimmed.contains("screen") || trimmed.contains("look at") {
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                "Capture desktop screenshot".to_string(),
                "Capturing GDI screen buffer to observe visible applications.".to_string(),
                Some("take_screenshot".to_string()),
                Some(json!({})),
                false,
            ));
        } else if trimmed.starts_with("list files") || trimmed.starts_with("ls") || trimmed.contains("directory") {
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                "List directory contents".to_string(),
                "Reading filesystem entries in current directory.".to_string(),
                Some("list_directory".to_string()),
                Some(json!({})),
                false,
            ));
        } else if trimmed.starts_with("find ") || trimmed.starts_with("search files ") || trimmed.contains("search for file") {
            let query = trimmed
                .strip_prefix("find ")
                .or_else(|| trimmed.strip_prefix("search files "))
                .or_else(|| trimmed.strip_prefix("search for file "))
                .unwrap_or(goal)
                .trim();
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Search disk for '{query}'"),
                format!("Searching recursively for pattern '{query}' across files."),
                Some("search_files".to_string()),
                Some(json!({ "pattern": query })),
                false,
            ));
        } else if trimmed.starts_with("search web ") || trimmed.starts_with("google ") || trimmed.starts_with("web search ") {
            let query = trimmed
                .strip_prefix("search web ")
                .or_else(|| trimmed.strip_prefix("google "))
                .or_else(|| trimmed.strip_prefix("web search "))
                .unwrap_or(goal)
                .trim();
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Search web for '{query}'"),
                format!("Querying DuckDuckGo for '{query}' to retrieve fresh information."),
                Some("web_search".to_string()),
                Some(json!({ "query": query })),
                false,
            ));
        } else if trimmed.starts_with("remember ") {
            let rest = trimmed.strip_prefix("remember ").unwrap_or("").trim();
            let (k, v) = rest.split_once(" that ").or_else(|| rest.split_once(':')).or_else(|| rest.split_once(' ')).unwrap_or(("fact", rest));
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Store memory key '{k}'"),
                format!("Writing '{k}' -> '{v}' into persistent long-term storage."),
                Some("remember".to_string()),
                Some(json!({ "key": k, "value": v })),
                false,
            ));
        } else if trimmed.contains("windows") || trimmed.contains("active window") {
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                "List open desktop windows".to_string(),
                "Enumerating top-level Win32 windows to understand user desktop state.".to_string(),
                Some("list_windows".to_string()),
                Some(json!({})),
                false,
            ));
        } else {
            // General multi-step assistant reasoning plan
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Understand and process intent: {goal}"),
                "Analyzing request and evaluating tool capabilities.".to_string(),
                None,
                None,
                false,
            ));
        }

        ExecutionPlan {
            version: plan_version,
            goal: goal.to_string(),
            steps,
            created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
            replan_reason: None,
        }
    }

    /// Re-evaluate the plan based on step results / observations.
    pub async fn replan(
        &self,
        current_plan: &ExecutionPlan,
        completed_step: &ExecutionStep,
        _tools: &ToolRegistry,
    ) -> Option<ExecutionPlan> {
        if completed_step.status == StepStatus::Failed {
            let new_version = current_plan.version + 1;
            let mut new_steps = current_plan.steps.clone();
            
            let retry_step = ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                new_steps.len() + 1,
                new_version,
                format!("Recover from failure in step {}", completed_step.step_number),
                "Attempting fallback strategy or diagnostic check.".to_string(),
                Some("get_system_stats".to_string()),
                Some(json!({})),
                false,
            );
            new_steps.push(retry_step);

            return Some(ExecutionPlan {
                version: new_version,
                goal: current_plan.goal.clone(),
                steps: new_steps,
                created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
                replan_reason: Some(format!("Step {} failed, appending fallback", completed_step.step_number)),
            });
        }
        None
    }
}
