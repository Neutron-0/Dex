//! Unified Closed-Loop Computer-Use Tool
//!
//! Exposes `ComputerUseEngine` (OBSERVE -> PLAN -> ACT -> VERIFY -> RECOVER)
//! as a first-class tool in `ToolRegistry`, governed by `AutonomyPolicy`.

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::computer_use::{
    ActionPrimitive, ActionRequest, AutonomyDecision, AutonomyPolicy, ComputerUseEngine,
    VerificationSpec,
};
use async_trait::async_trait;
use serde_json::json;

pub struct ComputerUseTool {
    engine: ComputerUseEngine,
    autonomy: AutonomyPolicy,
}

impl Default for ComputerUseTool {
    fn default() -> Self {
        Self::new()
    }
}

impl ComputerUseTool {
    pub fn new() -> Self {
        Self {
            engine: ComputerUseEngine::new(),
            autonomy: AutonomyPolicy::default(),
        }
    }
}

#[async_trait]
impl Tool for ComputerUseTool {
    fn id(&self) -> &'static str {
        "computer_use"
    }

    fn name(&self) -> &'static str {
        "Unified Computer-Use Engine"
    }

    fn description(&self) -> &'static str {
        "Closed-loop desktop intelligence (OBSERVE -> ACT -> VERIFY -> RECOVER) across Browser DOM, UI Automation, Set-of-Mark, Win32, and VLM."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["primitive"],
            "properties": {
                "primitive": {
                    "type": "string",
                    "description": "Typed interaction primitive (read_ui_state, capture_screenshot, inspect_browser, focus_window, switch_window, open_app, close_app, resize_move_window, click_element, double_click, right_click, type_text, send_hotkey, key_press_release, scroll, drag_drop, select_text, copy_selection, paste_text, wait_for_state, detect_dialog_or_error)"
                },
                "verify": {
                    "type": "object",
                    "description": "Optional VerificationSpec (none, window_focused, window_appeared, window_closed, element_present, file_exists, screen_changed, browser_title_or_url_changed)"
                },
                "step_id": { "type": "string", "description": "Optional caller idempotency/trace id reused across retries so duplicate dispatch can be detected" },
                "max_retries": { "type": "integer", "description": "Bounded recovery retries (default 2)" }
            }
        })
    }

    fn requires_approval(&self, args: &serde_json::Value) -> bool {
        let (_tier, decision) = self.autonomy.evaluate_tool(self.id(), args);
        matches!(
            decision,
            AutonomyDecision::RequireApproval { .. } | AutonomyDecision::Block { .. }
        )
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        // Enforce at the tool boundary, not only in callers: a direct
        // ToolRegistry/voice/future caller must not bypass RequireApproval
        // (previously only Block was enforced here and Tier3 actions ran).
        let (_tier, decision) = self.autonomy.evaluate_tool(self.id(), &args);
        match decision {
            AutonomyDecision::Block { reason } => {
                return Err(ToolError::PermissionDenied(reason));
            }
            AutonomyDecision::RequireApproval { reason } => {
                return Err(ToolError::PermissionDenied(format!(
                    "Approval required for this computer_use action ({reason}); route through the execution approval flow"
                )));
            }
            _ => {}
        }

        let primitive: ActionPrimitive = serde_json::from_value(args.clone())
            .map_err(|e| ToolError::InvalidArguments(format!("Invalid computer_use primitive: {e}")))?;

        // A malformed verify spec must fail loudly: silently downgrading to
        // VerificationSpec::None removed the post-action safety check the
        // caller believed was in place.
        let verify: VerificationSpec = match args.get("verify") {
            Some(v) => serde_json::from_value(v.clone()).map_err(|e| {
                ToolError::InvalidArguments(format!("Invalid 'verify' specification: {e}"))
            })?,
            None => VerificationSpec::None,
        };

        let max_retries = args
            .get("max_retries")
            .and_then(|v| v.as_u64())
            .unwrap_or(2)
            .min(4) as u32;

        let req = ActionRequest {
            task_id: args
                .get("task_id")
                .and_then(|v| v.as_str())
                .unwrap_or("ad_hoc")
                .to_string(),
            // Caller-supplied step_id keeps trace correlation across retries;
            // random-per-call ids made dedupe/audit impossible.
            step_id: args
                .get("step_id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            primitive,
            verify,
            max_retries,
            observation_ttl_ms: 5000,
        };

        let outcome = self.engine.execute_action(req, None).await;
        if outcome.success {
            Ok(ToolOutput::with_data(
                outcome.summary.clone(),
                serde_json::to_value(&outcome).unwrap_or_default(),
            ))
        } else {
            Err(ToolError::ExecutionFailed(outcome.summary))
        }
    }
}
