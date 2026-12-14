use super::llm::LlmClient;
use super::state::{DependencyType, ExecutionDependency, ExecutionPlan, ExecutionStep, StepStatus};
use crate::tools::ToolRegistry;
use serde_json::json;

pub struct Planner;

impl Default for Planner {
    fn default() -> Self {
        Self::new()
    }
}

impl Planner {
    pub fn new() -> Self {
        Self
    }

    /// Create an initial plan (Plan v1) for the given user goal.
    /// Uses dynamic LLM reasoning if configured, with zero-latency deterministic pattern fallback.
    pub async fn create_plan(
        &self,
        goal: &str,
        tools: &ToolRegistry,
    ) -> ExecutionPlan {
        let plan_version = 1;

        // 1. Try dynamic LLM planning if an LLM provider / API key / Local endpoint is configured and egress is allowed
        let llm = LlmClient::from_settings();
        let gate = crate::privacy::PrivacyGate::shared();
        let can_use_llm = llm.can_dispatch(gate);

        if can_use_llm {
            let available_tools = [
                ("get_system_stats", "Query Win32 kernel metrics for CPU, RAM, and battery state"),
                ("list_windows", "List all visible desktop application windows with titles and process IDs"),
                ("focus_window", "Bring an application window to foreground by title: {\"title\": string}"),
                ("wait_for_window", "Wait for a launched window/app to appear before focusing or typing: {\"query\": string, \"timeout_ms\": optional}"),
                ("wait_for_screen_change", "Wait until the screen settles (mode=settle, default) or visibly changes (mode=change) instead of a fixed sleep: {\"mode\": optional, \"timeout_ms\": optional, \"stable_ms\": optional}"),
                ("type_text", "Type simulated text into foreground window: {\"text\": string, \"expected_app\": optional app/window guard}"),
                ("take_screenshot", "Capture desktop screenshot buffer"),
                ("take_region_screenshot", "Capture a screenshot of one screen region instead of the whole desktop: {\"x\": int, \"y\": int, \"width\": int, \"height\": int}"),
                ("read_file", "Read text contents of a file on disk: {\"path\": string}"),
                ("write_file", "Write text contents to a file on disk: {\"path\": string, \"content\": string}"),
                ("list_directory", "List files and folders in directory: {\"path\": string}"),
                ("search_files", "Search disk recursively for files: {\"pattern\": string, \"root\": string}"),
                ("web_search", "Search the web via DuckDuckGo: {\"query\": string}"),
                ("fetch_url", "Fetch and parse web page contents to Markdown: {\"url\": string}"),
                ("deep_research", "Perform multi-query deep web research and synthesis: {\"topic\": string}"),
                ("control_hardware_setting", "Control hardware volume and media playback (volume_up, volume_down, volume_mute, media_play_pause, media_next, media_prev): {\"action\": string}"),
                ("vlm_visual_ground", "Locate visual UI elements on screen via natural language descriptions (e.g. 'play button', 'search bar in Spotify') and return coordinates: {\"target_description\": string}"),
                ("vlm_describe_screen", "Provide high-level visual description and interactive element inventory of what is currently on screen: {}"),
                ("find_ui_element", "Search active window for UI elements by name or class: {\"query\": string}"),
                ("execute_skill", "Execute instant native Windows script by ID: {\"skill_id\": string}"),
                ("launch_app", "Launch a Windows application by name: {\"app_name\": string}"),
                ("snap_window", "Snap active window: {\"position\": \"left\"|\"right\"|\"top\"|\"bottom\"|\"maximize\"|\"minimize\"}"),
                ("send_hotkey", "Send keyboard shortcut: {\"combination\": string}"),
                ("scroll_mouse", "Scroll mouse wheel: {\"delta_lines\": number}"),
                ("show_som_numbers", "Show Set-of-Marks numbered badges on clickable UI elements"),
                ("click_som_number", "Click UI element by badge number: {\"badge_number\": number}"),
                ("remember", "Store a fact into semantic memory: {\"key\": string, \"value\": string}"),
                ("recall", "Recall a fact from semantic memory: {\"key\": string}"),
                ("list_memories", "List all stored semantic memories"),
                ("get_active_context", "Read the active foreground window and application (no Git data): {}"),
                ("computer", "Desktop Computer-Use Agent: capture frame-anchored screenshot, click coordinates, drag, type text, send key shortcut, scroll, or wait: {\"action\": \"screenshot\"|\"wait\"|\"left_click\"|\"right_click\"|\"double_click\"|\"left_click_drag\"|\"type\"|\"key\"|\"scroll\", \"coordinate\": [x,y], \"text\": string}"),
                ("multi_app_orchestrator", "Coordinate workflows across multiple desktop apps and browser tabs (Antigravity, ChatGPT, Spotify, VS Code): {\"action\": \"switch_app\"|\"copy_selection\"|\"paste_text\"|\"antigravity_to_chatgpt\"|\"list_targets\", \"target_app\": string, \"text\": string}"),
                ("coding_agent", "Delegate background coding tasks and refactors in isolated Git worktrees: {\"action\": \"prepare_worktree\"|\"spawn_worker\"|\"check_status\"|\"clean_worktree\", \"task_name\": string}"),
                ("browser_dom_inspect", "Inspect live DOM tree and extract text from active browser tab via Chrome DevTools: {\"query\": string, \"extract_text\": boolean}"),
                ("browser_actuate", "Execute action in active browser tab: {\"action_type\": \"click\"|\"type\"|\"evaluate\"|\"navigate\", \"selector\": string, \"text\": string}"),
                ("browser_tabs", "Manage open browser tabs: {\"action\": \"list\"|\"switch\"|\"new\"|\"close\", \"tab_id\": string}"),
            ];

            if let Ok(llm_steps) = llm.generate_plan(goal, &available_tools, "").await {
                // Never trust the LLM's requires_approval flag alone: a
                // mistaken or prompt-injected plan could mark a terminal or
                // file-write step as pre-approved. Effective approval is the
                // OR of the LLM flag, the tool's own policy, and the
                // autonomy classification; Tier-4 Block steps are dropped.
                let policy = crate::computer_use::AutonomyPolicy::current();
                let steps = llm_steps
                    .into_iter()
                    .enumerate()
                    .filter_map(|(idx, s)| {
                        let null_args = serde_json::Value::Null;
                        let args_ref = s.tool_args.as_ref().unwrap_or(&null_args);
                        let (tool_required, autonomy_required, blocked) = match &s.tool_name {
                            Some(name) => {
                                let tool_required = tools
                                    .get(name)
                                    .map(|t| t.requires_approval(args_ref))
                                    .unwrap_or(false);
                                let (_, decision) = policy.evaluate_tool(name, args_ref);
                                let blocked = matches!(
                                    decision,
                                    crate::computer_use::AutonomyDecision::Block { .. }
                                );
                                let autonomy_required = matches!(
                                    decision,
                                    crate::computer_use::AutonomyDecision::RequireApproval { .. }
                                );
                                (tool_required, autonomy_required, blocked)
                            }
                            None => (false, false, false),
                        };
                        if blocked {
                            log::warn!(
                                target: "planner",
                                "dropping Tier-4 blocked step for tool '{}'",
                                s.tool_name.as_deref().unwrap_or("?")
                            );
                            return None;
                        }
                        // A hallucinated tool name would otherwise park the
                        // user for an approval and then fail with
                        // "Tool not found". Drop it at plan time instead.
                        if let Some(name) = s.tool_name.as_deref() {
                            if tools.get(name).is_none() {
                                log::warn!(
                                    target: "planner",
                                    "dropping step with unknown tool '{name}'"
                                );
                                return None;
                            }
                        }
                        Some(ExecutionStep::new(
                            uuid::Uuid::new_v4().to_string(),
                            idx + 1,
                            plan_version,
                            s.intent,
                            s.thought,
                            s.tool_name,
                            s.tool_args,
                            s.requires_approval || tool_required || autonomy_required,
                        ))
                    })
                    // Bound plan size: the executor runs at most 10 steps,
                    // and an unbounded LLM plan would bloat the plan-gate
                    // preview / persisted steps for no benefit.
                    .take(50)
                    .collect::<Vec<_>>();

                // Sequential plans execute in order: record the control-flow
                // dependency of each step on its predecessor (previously the
                // dependencies field was always empty despite being in the
                // serialized contract).
                let mut steps = steps;
                for i in 1..steps.len() {
                    let prerequisite = steps[i - 1].id.clone();
                    steps[i].dependencies.push(ExecutionDependency {
                        prerequisite_step_id: prerequisite,
                        dependency_type: DependencyType::ControlFlow,
                    });
                }

                if !steps.is_empty() {
                    return ExecutionPlan {
                        version: plan_version,
                        goal: goal.to_string(),
                        steps,
                        created_at_ms: chrono::Utc::now().timestamp_millis() as u64,
                        replan_reason: None,
                    };
                }
            }
        }

        // 2. Offline Deterministic Pattern Matcher Fallback
        self.create_offline_plan(goal, Some(tools))
    }

    /// Deterministic offline pattern-matcher planner (zero-latency, no network/LLM calls).
    pub fn create_offline_plan(&self, goal: &str, tools: Option<&ToolRegistry>) -> ExecutionPlan {
        let plan_version = 1;
        let trimmed = goal.trim().to_lowercase();
        let mut steps = Vec::new();

        if trimmed.contains("deep research") || trimmed.contains("research on ") || trimmed.contains("research about ") {
            let topic = trimmed
                .strip_prefix("deep research ")
                .or_else(|| trimmed.strip_prefix("research on "))
                .or_else(|| trimmed.strip_prefix("research about "))
                .or_else(|| trimmed.strip_prefix("research "))
                .unwrap_or(goal)
                .trim();
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Deep research '{topic}'"),
                format!("Executing comprehensive multi-engine search and synthesis on '{topic}'."),
                Some("deep_research".to_string()),
                Some(json!({ "topic": topic })),
                false,
            ));
        } else if trimmed.contains("screenshot") || trimmed.contains("screen capture") || trimmed.contains("capture screen") || trimmed.contains("look at the screen") || trimmed.contains("look at my screen") {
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
        } else if trimmed.contains("cpu") || trimmed.contains("ram usage") || trimmed.contains("memory usage") || trimmed.contains("system stat") || trimmed.contains("battery") {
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
        } else if trimmed.contains("show numbers") || trimmed.contains("voice access") || trimmed.contains("set of marks") {
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                "Overlay Set-of-Marks numbered badges".to_string(),
                "Displaying visual numbered badges on UI controls for voice interaction.".to_string(),
                Some("show_som_numbers".to_string()),
                Some(json!({})),
                false,
            ));
        } else if trimmed == "play" || trimmed.starts_with("play the song") || trimmed.starts_with("play music") || trimmed.starts_with("play song")
            || trimmed == "pause" || trimmed.starts_with("pause music") || trimmed.starts_with("pause the song")
            || trimmed == "resume" || trimmed.starts_with("resume music")
            || trimmed == "skip" || trimmed.starts_with("next track") || trimmed.starts_with("next song")
            || trimmed.starts_with("prev") || trimmed.starts_with("previous") {
            let action = if trimmed.contains("skip") || trimmed.contains("next") {
                "media_next"
            } else if trimmed.contains("prev") {
                "media_prev"
            } else {
                "media_play_pause"
            };
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                "Control media playback".to_string(),
                "Actuating Windows media key for playback control.".to_string(),
                Some("control_hardware_setting".to_string()),
                Some(json!({ "action": action })),
                false,
            ));
        } else if trimmed.starts_with("click ") || trimmed.starts_with("find on screen ") || trimmed.starts_with("locate on screen ") {
            let target = trimmed
                .strip_prefix("click ")
                .or_else(|| trimmed.strip_prefix("find on screen "))
                .or_else(|| trimmed.strip_prefix("locate on screen "))
                .unwrap_or(&trimmed);
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Visually locate '{target}' on screen"),
                format!("Using visual perception to locate '{target}' in the active window."),
                Some("vlm_visual_ground".to_string()),
                Some(json!({ "target_description": target })),
                false,
            ));
        } else if trimmed.starts_with("launch ") || trimmed.starts_with("open ") {
            let app = trimmed
                .strip_prefix("launch ")
                .or_else(|| trimmed.strip_prefix("open "))
                .unwrap_or("")
                .trim();
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Launch application '{app}'"),
                format!("Launching Windows executable for '{app}'."),
                Some("launch_app".to_string()),
                Some(json!({ "app_name": app })),
                false,
            ));
        } else if trimmed.starts_with("list files") || trimmed == "ls" || trimmed.starts_with("ls ") || trimmed.starts_with("ls -") || trimmed.contains("directory") {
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
        } else if trimmed.starts_with("search web ") || trimmed.starts_with("google ") || trimmed.starts_with("web search ") || trimmed.starts_with("search ") {
            let query = trimmed
                .strip_prefix("search web ")
                .or_else(|| trimmed.strip_prefix("google "))
                .or_else(|| trimmed.strip_prefix("web search "))
                .or_else(|| trimmed.strip_prefix("search "))
                .unwrap_or(goal)
                .trim();
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Search web for '{query}'"),
                format!("Querying multi-engine web search for '{query}' to retrieve fresh information."),
                Some("web_search".to_string()),
                Some(json!({ "query": query })),
                false,
            ));
        } else if trimmed.starts_with("remember ") {
            let rest = trimmed.strip_prefix("remember ").unwrap_or("").trim();
            // Explicit forms only: "<key>: <value>", "<key> is <value>", or
            // "remember that <value>" (key "fact"). The old split-on-first-
            // space made "remember that X" store under the garbage key "that".
            let (k, v) = if let Some((k, v)) = rest.split_once(':') {
                (k.trim(), v.trim())
            } else if let Some(after_that) = rest.strip_prefix("that ") {
                ("fact", after_that.trim())
            } else if let Some((k, v)) = rest.split_once(" is ") {
                (k.trim(), v.trim())
            } else {
                ("fact", rest)
            };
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
        } else if trimmed.starts_with("close ") && (trimmed.contains("window") || trimmed.contains("app")) {
            let target = trimmed
                .strip_prefix("close ")
                .unwrap_or("")
                .trim()
                .trim_end_matches(" window")
                .trim_end_matches(" windows")
                .trim_end_matches(" app")
                .trim();
            steps.push(ExecutionStep::new(
                uuid::Uuid::new_v4().to_string(),
                1,
                plan_version,
                format!("Close window '{target}'"),
                format!("Closing the window matching '{target}' (the app may prompt to save unsaved work)."),
                Some("computer_use".to_string()),
                Some(json!({ "primitive": "close_app", "title": target })),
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

        // Effective approval, same rule as the LLM planner: the hardcoded
        // `false` above previously let Tier3 tools (deep_research,
        // control_hardware_setting, path launches) run approval-free when
        // the LLM was unavailable. Blocked (Tier4) steps are cancelled with
        // the reason recorded instead of being dropped silently.
        {
            let policy = crate::computer_use::AutonomyPolicy::current();
            for step in steps.iter_mut() {
                if let Some(tool_id) = step.tool_name.clone() {
                    let args = step.tool_arguments.clone().unwrap_or(serde_json::Value::Null);
                    let (_tier, decision) = policy.evaluate_tool(&tool_id, &args);
                    match decision {
                        crate::computer_use::AutonomyDecision::Block { reason } => {
                            step.status = super::state::StepStatus::Cancelled;
                            step.error = Some(format!("Blocked by autonomy policy: {reason}"));
                        }
                        crate::computer_use::AutonomyDecision::RequireApproval { .. } => {
                            step.requires_approval = true;
                            step.status = super::state::StepStatus::WaitingApproval;
                        }
                        _ => {}
                    }
                    // Tool-level approval declaration is authoritative too
                    // (the LLM planner ORs it in; the offline path used to
                    // skip it and let the executor refuse at dispatch
                    // instead of parking for approval here).
                    if step.status != super::state::StepStatus::Cancelled {
                        let tool_requires = tools
                            .and_then(|reg| reg.get(&tool_id))
                            .map(|t| t.requires_approval(&args))
                            .unwrap_or(false);
                        if tool_requires {
                            step.requires_approval = true;
                            step.status = super::state::StepStatus::WaitingApproval;
                        }
                    }
                }
            }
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
