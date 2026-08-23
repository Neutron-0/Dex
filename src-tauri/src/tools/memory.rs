//! Semantic Memory Tools

use async_trait::async_trait;
use serde_json::json;
use crate::native::memory;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct RememberTool;
#[async_trait]
impl Tool for RememberTool {
    fn id(&self) -> &'static str { "remember" }
    fn name(&self) -> &'static str { "Remember Fact" }
    fn description(&self) -> &'static str { "Save a key-value fact into Dex's long-term memory." }
    fn category(&self) -> ToolCategory { ToolCategory::Memory }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["key", "value"],
            "properties": {
                "key": { "type": "string", "description": "Memory key" },
                "value": { "type": "string", "description": "Fact / value to remember" }
            }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let key = args.get("key").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'key'".into()))?;
        let val = args.get("value").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'value'".into()))?;
        let res = memory::remember(key, val).map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(res))
    }
}

pub struct RecallTool;
#[async_trait]
impl Tool for RecallTool {
    fn id(&self) -> &'static str { "recall" }
    fn name(&self) -> &'static str { "Recall Memory" }
    fn description(&self) -> &'static str { "Retrieve a saved fact from long-term memory by key." }
    fn category(&self) -> ToolCategory { ToolCategory::Memory }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["key"],
            "properties": { "key": { "type": "string", "description": "Memory key" } }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let key = args.get("key").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'key'".into()))?;
        match memory::recall(key) {
            Some(val) => Ok(ToolOutput::with_data(format!("{key}: {val}"), json!({ "key": key, "value": val }))),
            None => Err(ToolError::ExecutionFailed(format!("No memory found for '{key}'"))),
        }
    }
}

pub struct ListMemoriesTool;
#[async_trait]
impl Tool for ListMemoriesTool {
    fn id(&self) -> &'static str { "list_memories" }
    fn name(&self) -> &'static str { "List Memories" }
    fn description(&self) -> &'static str { "List all stored facts in long-term memory." }
    fn category(&self) -> ToolCategory { ToolCategory::Memory }
    fn input_schema(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    async fn execute(&self, _args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let mems = memory::list_memories();
        let summary = format!("Long-term memory ({} items):\n{}", mems.len(), mems.iter().map(|(k, v)| format!("- {k}: {v}")).collect::<Vec<_>>().join("\n"));
        Ok(ToolOutput::with_data(summary, serde_json::to_value(&mems).unwrap_or_default()))
    }
}
