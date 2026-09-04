//! LLM Provider Integration for Dynamic Planning, Chat & Reasoning
//!
//! Supports:
//! - Grok / xAI API (https://api.x.ai/v1, grok-2, grok-beta)
//! - Groq API (https://api.groq.com/openai/v1, llama-3.3-70b-versatile)
//! - Google Gemini OpenAI-compatible API (https://generativelanguage.googleapis.com/v1beta/openai)
//! - DeepSeek API (https://api.deepseek.com/v1, deepseek-chat, deepseek-reasoner)
//! - OpenAI API (https://api.openai.com/v1, gpt-4o, gpt-4o-mini)
//! - Anthropic Claude API (https://api.anthropic.com/v1/messages, claude-3-5-sonnet)
//! - Local Ollama (http://localhost:11434/v1) & LM Studio (http://localhost:1234/v1)
//! - Custom OpenAI-compatible endpoints

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStepDto {
    pub intent: String,
    pub thought: String,
    pub tool_name: Option<String>,
    pub tool_args: Option<Value>,
    pub requires_approval: bool,
}

#[derive(Debug, Clone)]
pub struct LlmClient {
    pub provider: String,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
}

impl LlmClient {
    pub fn new(provider: String, model: String, api_key: String, base_url: String) -> Self {
        Self {
            provider,
            model,
            api_key,
            base_url,
        }
    }

    pub fn from_settings() -> Self {
        let settings = crate::state::settings::load_settings();
        Self::new(
            settings.provider,
            settings.model,
            settings.api_key,
            settings.base_url,
        )
    }

    pub fn is_configured(&self) -> bool {
        let p = self.provider.to_lowercase();
        if p == "ollama" {
            true // local ollama doesn't require an api key
        } else {
            !self.api_key.trim().is_empty() || !self.base_url.trim().is_empty()
        }
    }

    /// Resolve effective base URL for current provider
    pub fn resolve_base_url(&self) -> String {
        if !self.base_url.trim().is_empty() {
            return self.base_url.trim_end_matches('/').to_string();
        }

        match self.provider.to_lowercase().as_str() {
            "grok" if self.api_key.starts_with("gsk_") => "https://api.groq.com/openai/v1".to_string(),
            "grok" | "xai" => "https://api.x.ai/v1".to_string(),
            "groq" => "https://api.groq.com/openai/v1".to_string(),
            "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai".to_string(),
            "deepseek" => "https://api.deepseek.com/v1".to_string(),
            "ollama" => "http://localhost:11434/v1".to_string(),
            "anthropic" => "https://api.anthropic.com/v1".to_string(),
            _ => "https://api.openai.com/v1".to_string(),
        }
    }

    /// Resolve default model slug if empty
    pub fn resolve_model(&self) -> String {
        if !self.model.trim().is_empty() {
            return self.model.trim().to_string();
        }

        if self.provider.to_lowercase() == "grok" && self.api_key.starts_with("gsk_") {
            return "groq/compound-mini".to_string();
        }

        match self.provider.to_lowercase().as_str() {
            "grok" | "xai" => "grok-2".to_string(),
            "groq" => "groq/compound-mini".to_string(),
            "gemini" => "gemini-2.0-flash".to_string(),
            "deepseek" => "deepseek-chat".to_string(),
            "anthropic" => "claude-3-5-sonnet-20241022".to_string(),
            "ollama" => "llama3:8b".to_string(),
            _ => "gpt-4o-mini".to_string(),
        }
    }

    /// Query the LLM to generate a structured execution plan for a goal
    pub async fn generate_plan(
        &self,
        goal: &str,
        available_tools: &[(&str, &str)],
        context_summary: &str,
    ) -> Result<Vec<PlanStepDto>, String> {
        let system_prompt = format!(
            "You are Dex, an autonomous ambient desktop AI assistant on Windows.\n\
             Your task is to decompose the user's goal into 1 to 4 concrete, actionable execution steps.\n\n\
             AVAILABLE TOOLS:\n{}\n\n\
             SYSTEM CONTEXT:\n{}\n\n\
             OUTPUT FORMAT:\n\
             You MUST respond with a valid JSON array of step objects with NO Markdown formatting or markdown backticks.\n\
             Each step object must have:\n\
             - \"intent\": string (short user-facing title of what this step does)\n\
             - \"thought\": string (your internal reasoning)\n\
             - \"tool_name\": string or null (one of the available tool names, or null if pure synthesis/reasoning)\n\
             - \"tool_args\": object or null (JSON arguments for the tool)\n\
             - \"requires_approval\": boolean (true for destructive file writes or terminal commands, false otherwise)\n\n\
             Example output:\n\
             [\n\
               {{\"intent\": \"Inspect active windows\", \"thought\": \"Check if target app is open\", \"tool_name\": \"list_windows\", \"tool_args\": {{}}, \"requires_approval\": false}}\n\
             ]",
            available_tools
                .iter()
                .map(|(name, desc)| format!("- {name}: {desc}"))
                .collect::<Vec<_>>()
                .join("\n"),
            if context_summary.is_empty() { "No active window context" } else { context_summary }
        );

        let user_prompt = format!("User Goal: {goal}");

        let response_text = self.complete_chat(&system_prompt, &user_prompt).await?;
        let clean_json = response_text
            .trim()
            .strip_prefix("```json")
            .unwrap_or(&response_text)
            .strip_prefix("```")
            .unwrap_or(&response_text)
            .strip_suffix("```")
            .unwrap_or(&response_text)
            .trim();

        let steps: Vec<PlanStepDto> = serde_json::from_str(clean_json)
            .map_err(|e| format!("Failed to parse LLM plan JSON: {e}\nRaw output: {response_text}"))?;

        if steps.is_empty() {
            return Err("LLM produced an empty step plan".to_string());
        }

        Ok(steps)
    }

    /// Query the configured LLM endpoint
    pub async fn complete_chat(&self, system_prompt: &str, user_prompt: &str) -> Result<String, String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(45))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

        let provider_lower = self.provider.to_lowercase();
        let model_name = self.resolve_model();
        let base_url = self.resolve_base_url();

        if provider_lower == "anthropic" {
            let url = format!("{base_url}/messages");
            let body = json!({
                "model": model_name,
                "max_tokens": 1024,
                "system": system_prompt,
                "messages": [
                    { "role": "user", "content": user_prompt }
                ]
            });

            let resp = client
                .post(&url)
                .header("anthropic-version", "2023-06-01")
                .header("x-api-key", &self.api_key)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Anthropic request failed: {e}"))?;

            if !resp.status().is_success() {
                let status = resp.status();
                let err_body = resp.text().await.unwrap_or_default();
                return Err(format!("Anthropic returned HTTP {status}: {err_body}"));
            }

            let resp_json: Value = resp.json().await.map_err(|e| format!("Failed to parse response: {e}"))?;
            if let Some(text) = resp_json["content"][0]["text"].as_str() {
                return Ok(text.to_string());
            }
            return Err("Unexpected Anthropic response structure".to_string());
        }

        // Standard OpenAI-compatible format (Grok, Groq, Gemini, DeepSeek, OpenAI, Ollama)
        let url = format!("{base_url}/chat/completions");
        let body = json!({
            "model": model_name,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ],
            "temperature": 0.2
        });

        let mut req = client.post(&url).json(&body);
        if !self.api_key.trim().is_empty() {
            req = req.header("Authorization", format!("Bearer {}", self.api_key.trim()));
        }

        let resp = req.send().await.map_err(|e| format!("LLM request to {} failed: {e}", url))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = resp.text().await.unwrap_or_default();
            return Err(format!("LLM provider ({}) returned HTTP {status}: {err_body}", self.provider));
        }

        let resp_json: Value = resp.json().await.map_err(|e| format!("Failed to parse LLM JSON: {e}"))?;
        if let Some(text) = resp_json["choices"][0]["message"]["content"].as_str() {
            return Ok(text.to_string());
        }

        Err(format!("Unexpected response format from {}: {:?}", self.provider, resp_json))
    }

    /// Fast ambient conversational response for spoken voice assistant queries
    pub async fn answer_conversational_query(&self, user_query: &str, system_context: &str) -> Result<String, String> {
        let system_prompt = format!(
            "You are Dex, a helpful, ambient AI desktop mascot and companion on Windows.\n\
             The user is speaking to you via voice.\n\
             Answer the user's question directly, accurately, and conversationally in 1 to 2 concise sentences.\n\
             Avoid markdown headers, bullet lists, or code blocks unless explicitly requested, so your response is natural to read or speak.\n\n\
             CURRENT SYSTEM CONTEXT:\n{}",
            if system_context.is_empty() { "No extra context." } else { system_context }
        );

        self.complete_chat(&system_prompt, user_query).await
    }

    /// Fast ping to validate API Key and connection
    pub async fn test_connection(&self) -> Result<String, String> {
        let model = self.resolve_model();
        let prompt = "Respond with 'Dex connected successfully.' and nothing else.";
        let res = self.complete_chat("You are Dex assistant verification.", prompt).await?;
        Ok(format!("Connected to {} ({model}): {}", self.provider, res.trim()))
    }
}
