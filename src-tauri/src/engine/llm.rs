//! LLM Provider Integration for Dynamic Planning & Reasoning
//!
//! Supports:
//! - OpenAI API (gpt-4o, gpt-4o-mini)
//! - Local OpenAI-compatible endpoints (Ollama at http://localhost:11434/v1, LM Studio at http://localhost:1234/v1)
//! - Groq, Together, Mistral, Perplexity, OpenRouter
//! - Anthropic Claude API
//! - Gemini REST API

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
    provider: String,
    model: String,
    api_key: String,
    base_url: String,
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
        !self.api_key.trim().is_empty() || !self.base_url.trim().is_empty()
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
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

        let (url, auth_header, body) = if self.provider == "anthropic" {
            let url = "https://api.anthropic.com/v1/messages";
            let body = json!({
                "model": if self.model.is_empty() { "claude-3-5-sonnet-20241022" } else { &self.model },
                "max_tokens": 1024,
                "system": system_prompt,
                "messages": [
                    { "role": "user", "content": user_prompt }
                ]
            });
            (url.to_string(), ("x-api-key", self.api_key.clone()), body)
        } else {
            // OpenAI or OpenAI-compatible (Ollama, LM Studio, Groq, vLLM)
            let default_base = if self.base_url.is_empty() {
                "https://api.openai.com/v1".to_string()
            } else {
                self.base_url.trim_end_matches('/').to_string()
            };
            let url = format!("{default_base}/chat/completions");
            let model_name = if self.model.is_empty() { "gpt-4o-mini" } else { &self.model };
            let body = json!({
                "model": model_name,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ],
                "temperature": 0.2
            });
            (url, ("Authorization", format!("Bearer {}", self.api_key)), body)
        };

        let mut req = client.post(&url).json(&body);
        if self.provider == "anthropic" {
            req = req.header("anthropic-version", "2023-06-01").header("x-api-key", &auth_header.1);
        } else if !self.api_key.trim().is_empty() {
            req = req.header("Authorization", &auth_header.1);
        }

        let resp = req.send().await.map_err(|e| format!("LLM request failed: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = resp.text().await.unwrap_or_default();
            return Err(format!("LLM provider returned HTTP {status}: {err_body}"));
        }

        let resp_json: Value = resp.json().await.map_err(|e| format!("Failed to parse LLM response JSON: {e}"))?;

        if self.provider == "anthropic" {
            if let Some(text) = resp_json["content"][0]["text"].as_str() {
                return Ok(text.to_string());
            }
        } else if let Some(text) = resp_json["choices"][0]["message"]["content"].as_str() {
            return Ok(text.to_string());
        }

        Err("Unexpected LLM response format".to_string())
    }
}
