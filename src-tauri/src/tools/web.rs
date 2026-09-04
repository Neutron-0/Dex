//! Web Tools & Deep Research Intelligence

use async_trait::async_trait;
use serde_json::json;
use crate::native::web;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct WebSearchTool;
#[async_trait]
impl Tool for WebSearchTool {
    fn id(&self) -> &'static str { "web_search" }
    fn name(&self) -> &'static str { "Web Search" }
    fn description(&self) -> &'static str { "Search DuckDuckGo for live real-time web results and snippets." }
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

pub struct DeepResearchTool;
#[async_trait]
impl Tool for DeepResearchTool {
    fn id(&self) -> &'static str { "deep_research" }
    fn name(&self) -> &'static str { "Autonomous Deep Research" }
    fn description(&self) -> &'static str { "Performs multi-source web research, scrapes full articles, and synthesizes a structured intelligence report." }
    fn category(&self) -> ToolCategory { ToolCategory::Web }
    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["topic"],
            "properties": { "topic": { "type": "string", "description": "Topic or query to deeply investigate" } }
        })
    }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let topic = args.get("topic").and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArguments("Missing 'topic'".into()))?;
        let report = web::deep_research_topic(topic).await.map_err(ToolError::ExecutionFailed)?;

        let summary = report.spoken_summary.clone();
        Ok(ToolOutput::with_data(summary, json!({
            "topic": report.topic,
            "spoken_summary": report.spoken_summary,
            "full_report_markdown": report.full_report_markdown,
            "sources": report.sources,
            "duration_ms": report.duration_ms,
            "saved_file_path": report.saved_file_path,
        })))
    }
}
