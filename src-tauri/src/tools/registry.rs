//! Unified Native Tool Registry
//!
//! Exposes structured metadata, JSON schemas, approval flags, and asynchronous
//! execution for all Dex capabilities without any UI coupling.

use async_trait::async_trait;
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
        self.tools.insert(tool.id().to_string(), tool);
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

    pub async fn execute(&self, id: &str, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let tool = self.get(id).ok_or_else(|| ToolError::NotFound(format!("Tool '{id}' is not registered")))?;
        tool.execute(args).await
    }
}
