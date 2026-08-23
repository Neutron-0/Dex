use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;

use crate::settings::AppSettings;

/// Status of an individual execution step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepStatus {
    Pending,
    Executing,
    Success,
    Failed(String),
}

/// An individual reasoning and action step in an autonomous agent plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub step_number: usize,
    pub thought: String,
    pub tool_name: Option<String>,
    pub tool_arguments: Option<serde_json::Value>,
    pub observation: Option<String>,
    pub status: StepStatus,
}

/// The state of an active multi-step autonomous plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentPlan {
    pub goal: String,
    pub steps: Vec<PlanStep>,
    pub is_complete: bool,
    pub final_answer: Option<String>,
}

impl AgentPlan {
    pub fn new(goal: String) -> Self {
        Self {
            goal,
            steps: Vec::new(),
            is_complete: false,
            final_answer: None,
        }
    }

    pub fn add_step(&mut self, thought: String, tool: Option<String>, args: Option<serde_json::Value>) -> usize {
        let step_number = self.steps.len() + 1;
        self.steps.push(PlanStep {
            step_number,
            thought,
            tool_name: tool,
            tool_arguments: args,
            observation: None,
            status: StepStatus::Pending,
        });
        step_number
    }

    pub fn complete_step(&mut self, step_idx: usize, observation: String, is_success: bool) {
        if let Some(step) = self.steps.get_mut(step_idx) {
            step.observation = Some(observation.clone());
            step.status = if is_success {
                StepStatus::Success
            } else {
                StepStatus::Failed(observation)
            };
        }
    }
}

/// Execute a tool call against Dex's native tool catalog.
pub async fn execute_tool_call(
    tool_name: &str,
    args: &serde_json::Value,
    _settings: &AppSettings,
) -> Result<String, String> {
    match tool_name {
        // ── 1. Filesystem Tools ──
        "read_file" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            crate::files::read_file(path)
        }
        "write_file" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            crate::files::write_file(path, content)
        }
        "search_files" => {
            let pattern = args.get("pattern").and_then(|v| v.as_str()).unwrap_or("");
            let root = args.get("root").and_then(|v| v.as_str());
            let list = crate::files::search_files(pattern, root)?;
            let summary = list.into_iter().take(20).map(|f| format!("{} ({} bytes)", f.path, f.size_bytes)).collect::<Vec<_>>().join("\n");
            Ok(summary)
        }
        "list_directory" => {
            let path = args.get("path").and_then(|v| v.as_str());
            let list = crate::files::list_directory(path)?;
            let summary = list.into_iter().take(30).map(|f| format!("{} [{}]", f.name, if f.is_dir { "DIR" } else { "FILE" })).collect::<Vec<_>>().join("\n");
            Ok(summary)
        }

        // ── 2. Web Tools ──
        "web_search" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            crate::web::web_search(query).await
        }
        "fetch_url" => {
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
            crate::web::fetch_url(url).await
        }

        // ── 3. Memory Tools ──
        "remember" => {
            let key = args.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let val = args.get("value").and_then(|v| v.as_str()).unwrap_or("");
            crate::memory::remember(key, val)
        }
        "recall" => {
            let key = args.get("key").and_then(|v| v.as_str()).unwrap_or("");
            match crate::memory::recall(key) {
                Some(v) => Ok(v),
                None => Err(format!("No memory found for key: {key}")),
            }
        }
        "forget" => {
            let key = args.get("key").and_then(|v| v.as_str()).unwrap_or("");
            crate::memory::forget(key)
        }
        "list_memories" => {
            let mems = crate::memory::list_memories();
            let summary = mems.into_iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
            Ok(summary)
        }

        // ── 4. Vision Tools ──
        "take_screenshot" => {
            let (b64, len) = crate::screen::capture_screen_base64()?;
            Ok(format!("Screenshot captured ({len} bytes, base64: {}...)", &b64[..40.min(b64.len())]))
        }
        "capture_screen_region" => {
            let x = args.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = args.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let w = args.get("width").and_then(|v| v.as_i64()).unwrap_or(400) as i32;
            let h = args.get("height").and_then(|v| v.as_i64()).unwrap_or(300) as i32;
            let b64 = crate::screen::capture_region_base64(x, y, w, h)?;
            Ok(format!("Region screenshot captured ({w}x{h}, base64: {}...)", &b64[..40.min(b64.len())]))
        }

        // ── 5. System, Window & OS Tools ──
        sys_tool => crate::system::execute_action(sys_tool, args),
    }
}

/// Execute a multi-step plan autonomously with live step reporting.
pub async fn run_agent_workflow(
    mut plan: AgentPlan,
    delta_tx: Option<Sender<String>>,
    settings: &AppSettings,
) -> AgentPlan {
    let max_steps = 8;
    let mut step_count = 0;

    while !plan.is_complete && step_count < max_steps {
        step_count += 1;

        if let Some(tx) = &delta_tx {
            let _ = tx.send(format!("\n[Step {}/{}: Executing workflow plan...]\n", step_count, max_steps));
        }

        // Look for pending step
        let pending_idx = plan
            .steps
            .iter()
            .position(|s| s.status == StepStatus::Pending);

        if let Some(idx) = pending_idx {
            let (tool_name, args) = {
                let step = &plan.steps[idx];
                (step.tool_name.clone(), step.tool_arguments.clone())
            };

            if let Some(tool) = tool_name {
                let args_val = args.unwrap_or(serde_json::Value::Null);
                if let Some(tx) = &delta_tx {
                    let _ = tx.send(format!("[Action: {tool}]\n"));
                }

                let outcome = execute_tool_call(&tool, &args_val, settings).await;
                match outcome {
                    Ok(obs) => {
                        if let Some(tx) = &delta_tx {
                            let _ = tx.send(format!("[Observation: {}]\n", if obs.len() > 100 { format!("{}...", &obs[..100]) } else { obs.clone() }));
                        }
                        plan.complete_step(idx, obs, true);
                    }
                    Err(e) => {
                        if let Some(tx) = &delta_tx {
                            let _ = tx.send(format!("[Action Failed: {e}]\n"));
                        }
                        plan.complete_step(idx, e, false);
                    }
                }
            } else {
                plan.complete_step(idx, "No tool required".to_string(), true);
            }
        } else {
            plan.is_complete = true;
            break;
        }
    }

    plan.is_complete = true;
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_plan_lifecycle() {
        let mut plan = AgentPlan::new("Check system battery and read notes".to_string());
        assert_eq!(plan.steps.len(), 0);
        let s1 = plan.add_step("Checking battery".to_string(), Some("get_battery_info".to_string()), None);
        assert_eq!(s1, 1);
        assert_eq!(plan.steps[0].status, StepStatus::Pending);

        plan.complete_step(0, "Battery: 85%".to_string(), true);
        assert_eq!(plan.steps[0].status, StepStatus::Success);
        assert_eq!(plan.steps[0].observation.as_deref(), Some("Battery: 85%"));
    }

    #[tokio::test]
    async fn execute_native_tool_battery() {
        let settings = AppSettings::default();
        let res = execute_tool_call("get_battery_info", &serde_json::Value::Null, &settings).await;
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn execute_unknown_tool_fails_gracefully() {
        let settings = AppSettings::default();
        let res = execute_tool_call("nonexistent_tool_123", &serde_json::Value::Null, &settings).await;
        assert!(res.is_err());
    }
}
