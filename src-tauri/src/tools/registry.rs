//! Unified Native Tool Registry
//!
//! Exposes structured metadata, JSON schemas, approval flags, and asynchronous
//! execution for all Dex capabilities without any UI coupling.

use async_trait::async_trait;
use futures_util::FutureExt as _;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCategory {
    System,
    Files,
    Screen,
    Web,
    Memory,
    Voice,
    Windows,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: ToolCategory,
    pub input_schema: serde_json::Value,
    pub requires_approval: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    /// Concise human-readable summary for events / cards
    pub summary: String,
    /// Optional full data (JSON / text / Base64)
    pub full_data: Option<serde_json::Value>,
    /// Whether the output was stored as a large payload reference
    pub payload_ref: Option<String>,
}

impl ToolOutput {
    pub fn text(summary: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            full_data: None,
            payload_ref: None,
        }
    }

    pub fn with_data(summary: impl Into<String>, data: serde_json::Value) -> Self {
        Self {
            summary: summary.into(),
            full_data: Some(data),
            payload_ref: None,
        }
    }

    pub fn with_payload_ref(summary: impl Into<String>, payload_ref: impl Into<String>, data: serde_json::Value) -> Self {
        Self {
            summary: summary.into(),
            full_data: Some(data),
            payload_ref: Some(payload_ref.into()),
        }
    }
}

#[derive(Debug)]
pub enum ToolError {
    InvalidArguments(String),
    ExecutionFailed(String),
    PermissionDenied(String),
    NotFound(String),
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolError::InvalidArguments(s) => write!(f, "Invalid tool arguments: {s}"),
            ToolError::ExecutionFailed(s) => write!(f, "Tool execution failed: {s}"),
            ToolError::PermissionDenied(s) => write!(f, "Tool permission denied: {s}"),
            ToolError::NotFound(s) => write!(f, "Tool not found: {s}"),
        }
    }
}

impl std::error::Error for ToolError {}

#[async_trait]
pub trait Tool: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn category(&self) -> ToolCategory;
    fn input_schema(&self) -> serde_json::Value;
    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        false
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError>;
}

/// Registry holding all registered tools.
#[derive(Clone, Default)]
pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
        }
    }

    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        // Duplicate registration previously overwrote silently — a shadow
        // tool with different approval behavior could replace a safer one.
        if self.tools.insert(tool.id().to_string(), tool).is_some() {
            log::warn!(target: "tools", "duplicate tool registration overwrote an existing tool");
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn Tool>> {
        self.tools.get(id).cloned()
    }

    pub fn list_definitions(&self) -> Vec<ToolDefinition> {
        self.tools
            .values()
            .map(|t| ToolDefinition {
                id: t.id().to_string(),
                name: t.name().to_string(),
                description: t.description().to_string(),
                category: t.category(),
                input_schema: t.input_schema(),
                requires_approval: t.requires_approval(&serde_json::Value::Null),
            })
            .collect()
    }

    /// Dispatch with the central safety floor. Un-vetted callers (direct IPC,
    /// tests, future integrations) get both the Tier-4 block *and* the
    /// approval requirement: a tool whose effect is Tier 3/reversible-gated
    /// must not actuate just because a caller reached the registry directly.
    pub async fn execute(&self, id: &str, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        self.dispatch(id, args, false).await
    }

    /// Dispatch a call whose approval decision was already taken by an
    /// approval-capable flow (ReAct agent loop, plan executor with approval
    /// records, or an explicit deterministic voice command). Only Tier-4
    /// blocking remains absolute here; without this path, an approved Tier-3
    /// step could never run because the tool-level gate is stateless.
    pub async fn execute_approved(
        &self,
        id: &str,
        args: serde_json::Value,
    ) -> Result<ToolOutput, ToolError> {
        self.dispatch(id, args, true).await
    }

    async fn dispatch(
        &self,
        id: &str,
        args: serde_json::Value,
        pre_approved: bool,
    ) -> Result<ToolOutput, ToolError> {
        let tool = self.get(id).ok_or_else(|| ToolError::NotFound(format!("Tool '{id}' is not registered")))?;
        // Central fail-closed floor: Tier4-blocked invocations are refused
        // no matter which caller path reaches the registry (agent loop,
        // executor, bridge, voice). RequireApproval is enforced for callers
        // that cannot demonstrate an approval decision; approved executions
        // arrive through `execute_approved`.
        let (_tier, decision) = crate::computer_use::AutonomyPolicy::current().evaluate_tool(id, &args);
        match decision {
            crate::computer_use::AutonomyDecision::Block { reason } => {
                return Err(ToolError::PermissionDenied(reason));
            }
            crate::computer_use::AutonomyDecision::RequireApproval { reason } if !pre_approved => {
                return Err(ToolError::PermissionDenied(format!(
                    "Approval required for tool '{id}' ({reason}); route through the execution approval flow"
                )));
            }
            _ => {}
        }
        // The tool's own `requires_approval(args)` declaration is a second,
        // stricter gate (e.g. browser actuation and desktop input). The
        // autonomy tier alone can rate an effect as reversible, but the
        // tool author knows that untrusted observations must not drive it.
        // Honour it here so an unvetted caller cannot reach an
        // approval-gated tool by picking a low tier.
        if !pre_approved && tool.requires_approval(&args) {
            return Err(ToolError::PermissionDenied(format!(
                "Approval required for tool '{id}'; route through the execution approval flow"
            )));
        }
        // Panic isolation: a panicking tool must fail its step, not unwind
        // through the executor/agent loop (which would abort the whole run
        // — and wedged it pre-recovery). Convert to ExecutionFailed here,
        // the single choke point for every dispatch path.
        match std::panic::AssertUnwindSafe(tool.execute(args)).catch_unwind().await {
            Ok(result) => result,
            Err(_) => {
                log::error!(target: "tools", "tool '{id}' panicked during execution; converting to step failure");
                Err(ToolError::ExecutionFailed(format!(
                    "Tool '{id}' panicked during execution (internal error)"
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PanicTool;
    struct OkTool;
    struct ApprovalGatedTool;

    #[async_trait]
    impl Tool for ApprovalGatedTool {
        fn id(&self) -> &'static str {
            // Reuse a Tier-0 tool id on purpose: the autonomy policy rates
            // this call as freely allowed, so only the tool's own approval
            // declaration can refuse it.
            "take_screenshot"
        }
        fn name(&self) -> &'static str {
            "Approval Gated Tool"
        }
        fn description(&self) -> &'static str {
            "Declares that its effect always needs approval"
        }
        fn category(&self) -> ToolCategory {
            ToolCategory::System
        }
        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        fn requires_approval(&self, _args: &serde_json::Value) -> bool {
            true
        }
        async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
            Ok(ToolOutput::text("actuated"))
        }
    }

    #[async_trait]
    impl Tool for PanicTool {
        fn id(&self) -> &'static str {
            "panic_tool"
        }
        fn name(&self) -> &'static str {
            "Panic Tool"
        }
        fn description(&self) -> &'static str {
            "Always panics"
        }
        fn category(&self) -> ToolCategory {
            ToolCategory::System
        }
        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
            panic!("intentional test panic");
        }
    }

    #[async_trait]
    impl Tool for OkTool {
        fn id(&self) -> &'static str {
            "ok_tool"
        }
        fn name(&self) -> &'static str {
            "OK Tool"
        }
        fn description(&self) -> &'static str {
            "Always succeeds"
        }
        fn category(&self) -> ToolCategory {
            ToolCategory::System
        }
        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({})
        }
        async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
            Ok(ToolOutput::text("fine"))
        }
    }

    #[tokio::test]
    async fn panicking_tool_becomes_step_failure_not_unwind() {
        let mut reg = ToolRegistry::new();
        reg.register(Arc::new(PanicTool));
        reg.register(Arc::new(OkTool));

        // Test tools are not in the autonomy classifier's allowlist, so they
        // intentionally land in the approval-required tier; use the approved
        // path to reach the panic handler itself.
        let err = reg
            .execute_approved("panic_tool", serde_json::json!({}))
            .await
            .expect_err("panic must convert to Err, not unwind");
        assert!(
            matches!(&err, ToolError::ExecutionFailed(m) if m.contains("panicked")),
            "unexpected error: {err:?}"
        );

        // Registry stays usable after the panic.
        let ok = reg
            .execute_approved("ok_tool", serde_json::json!({}))
            .await
            .expect("registry must remain usable");
        assert_eq!(ok.summary, "fine");
    }

    #[tokio::test]
    async fn unapproved_tier3_tool_is_refused_by_plain_execute() {
        let mut reg = ToolRegistry::new();
        reg.register(Arc::new(OkTool));

        // A hypothetical direct caller (test, future IPC, bridge) must not
        // actuate an approval-gated tool just by reaching the registry.
        let err = reg
            .execute("ok_tool", serde_json::json!({}))
            .await
            .expect_err("approval-gated tool must be refused");
        assert!(
            matches!(&err, ToolError::PermissionDenied(m) if m.contains("Approval required")),
            "unexpected error: {err:?}"
        );

        // The approval-capable path still runs it.
        let ok = reg
            .execute_approved("ok_tool", serde_json::json!({}))
            .await
            .expect("approved dispatch must succeed");
        assert_eq!(ok.summary, "fine");
    }

    #[tokio::test]
    async fn tool_declared_approval_gate_is_enforced_by_the_registry() {
        let mut reg = ToolRegistry::new();
        reg.register(Arc::new(ApprovalGatedTool));

        // Even if the autonomy tier would allow the call, the tool's own
        // approval declaration must hold for unvetted callers.
        let err = reg
            .execute("take_screenshot", serde_json::json!({}))
            .await
            .expect_err("tool-declared approval gate must be refused");
        assert!(
            matches!(&err, ToolError::PermissionDenied(m) if m.contains("Approval required")),
            "unexpected error: {err:?}"
        );

        let ok = reg
            .execute_approved("take_screenshot", serde_json::json!({}))
            .await
            .expect("approved dispatch must succeed");
        assert_eq!(ok.summary, "actuated");
    }
}
