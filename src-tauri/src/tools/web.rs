//! Web Tools

use async_trait::async_trait;
use serde_json::json;
use crate::native::web;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct WebSearchTool;
#[async_trait]
impl Tool for WebSearchTool {
    fn id(&self) -> &'static str { "web_search" }
    fn name(&self) -> &'static str { "Web Search" }
    fn description(&self) -> &'static str { "Search DuckDuckGo for real-time web results and snippets." }
    fn category(&self) -> ToolCategory { ToolCategory::Web }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["query"],
            "properties": { "query": { "type": "string", "description": "Web search query" } }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let query = args.get("query").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'query'".into()))?;
        let res = web::web_search(query).await.map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(res))
    }
}

pub struct FetchUrlTool;
#[async_trait]
impl Tool for FetchUrlTool {
    fn id(&self) -> &'static str { "fetch_url" }
    fn name(&self) -> &'static str { "Fetch URL" }
    fn description(&self) -> &'static str { "Fetch and clean text content from a web page URL." }
    fn category(&self) -> ToolCategory { ToolCategory::Web }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["url"],
            "properties": { "url": { "type": "string", "description": "URL to fetch" } }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let url = args.get("url").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'url'".into()))?;
        let res = web::fetch_url(url).await.map_err(ToolError::ExecutionFailed)?;
        Ok(ToolOutput::text(res))
    }
}
