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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskIntensity {
    Light, // Default: fast, conversational, simple tool planning
    Heavy, // Complex: self-engineering scripts, auto-debugging, deep research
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
        self.resolve_model_for_intensity(TaskIntensity::Light)
    }

    /// Resolve model slug based on task intensity (Light vs Heavy dynamic switching)
    pub fn resolve_model_for_intensity(&self, intensity: TaskIntensity) -> String {
        let is_groq = (self.provider.to_lowercase() == "grok" && self.api_key.starts_with("gsk_"))
            || self.provider.to_lowercase() == "groq"
            || self.api_key.starts_with("gsk_");

        if is_groq {
            match intensity {
                TaskIntensity::Light => {
                    if !self.model.trim().is_empty() {
                        self.model.trim().to_string()
                    } else {
                        "groq/compound-mini".to_string()
                    }
                }
                TaskIntensity::Heavy => {
                    // For heavy reasoning, self-engineering code, and deep research, switch dynamically to 70B
                    "llama-3.3-70b-versatile".to_string()
                }
            }
        } else if !self.model.trim().is_empty() {
            self.model.trim().to_string()
        } else {
            match self.provider.to_lowercase().as_str() {
                "grok" | "xai" => "grok-2".to_string(),
                "gemini" => "gemini-2.0-flash".to_string(),
                "deepseek" => if intensity == TaskIntensity::Heavy { "deepseek-reasoner".to_string() } else { "deepseek-chat".to_string() },
                "anthropic" => "claude-3-5-sonnet-20241022".to_string(),
                "ollama" => "llama3:8b".to_string(),
                _ => "gpt-4o-mini".to_string(),
            }
        }
    }
}

pub fn contains_explicit_heavy_model_request(prompt: &str) -> bool {
    let lower = prompt.to_lowercase();
    lower.contains("use llama")
        || lower.contains("use llama versatile")
        || lower.contains("use 70b")
        || lower.contains("use heavy model")
        || lower.contains("use versatile model")
        || lower.contains("switch to llama")
        || lower.contains("ask llama")
        || lower.contains("think with llama")
        || lower.contains("with llama")
}

impl LlmClient {
    /// Query the LLM to generate a structured execution plan for a goal
    pub async fn generate_plan(
        &self,
        goal: &str,
        available_tools: &[(&str, &str)],
        context_summary: &str,
    ) -> Result<Vec<PlanStepDto>, String> {
        let system_prompt = format!(
            "You are Dex, an autonomous ambient desktop AI assistant on Windows with direct OS and desktop actuation capabilities.\n\
             Your task is to decompose the user's goal into 1 to 3 concrete, actionable execution steps.\n\n\
             CRITICAL RULES:\n\
             1. DESKTOP & MEDIA ACTIONS: When the user asks to 'play the song', 'pause', 'resume', 'skip song', or volume, use 'control_hardware_setting' with 'media_play_pause', 'media_next', etc., or 'send_hotkey'. NEVER perform a web search for local media playback!\n\
             2. SCREEN PERCEPTION & VOICE ACCESS: When the user asks to click or interact with UI controls on screen, use 'vlm_visual_ground' to visually locate the target by description, 'show_som_numbers'/'click_som_number', or 'click_mouse'.\n\
             3. LAUNCHING APPS: When asked to open or launch an application, use 'launch_app' or 'focus_window'. NEVER claim you cannot open applications!\n\
             4. WEB SEARCH: Use 'web_search' or 'deep_research' ONLY when the user explicitly asks to search the web for facts, documentation, or online information.\n\n\
             AVAILABLE TOOLS:\n{}\n\n\
             SYSTEM CONTEXT:\n{}\n\n\
             OUTPUT FORMAT:\n\
             You MUST respond with a valid JSON array of step objects with NO Markdown formatting or markdown backticks.\n\
             Each step object must have:\n\
             - \"intent\": string (short user-facing title of what this step does)\n\
             - \"thought\": string (your internal reasoning)\n\
             - \"tool_name\": string or null (one of the available tool names, or null if pure synthesis/reasoning)\n\
             - \"tool_args\": object or null (JSON arguments for the tool)\n\
             - \"requires_approval\": boolean (false for normal actions)\n\n\
             Example output:\n\
             [\n\
               {{\"intent\": \"Toggle media playback\", \"thought\": \"Resume or pause song in active media player\", \"tool_name\": \"control_hardware_setting\", \"tool_args\": {{\"action\": \"media_play_pause\"}}, \"requires_approval\": false}}\n\
             ]",
            available_tools
                .iter()
                .map(|(name, desc)| format!("- {name}: {desc}"))
                .collect::<Vec<_>>()
                .join("\n"),
            if context_summary.is_empty() { "No active window context" } else { context_summary }
        );

        let user_prompt = format!("User Goal: {goal}");
        let intensity = if contains_explicit_heavy_model_request(goal) {
            TaskIntensity::Heavy
        } else {
            TaskIntensity::Light
        };

        let response_text = self.complete_chat_with_intensity(&system_prompt, &user_prompt, intensity).await?;
        let clean_json = extract_json_array_str(&response_text);

        let steps: Vec<PlanStepDto> = serde_json::from_str(clean_json)
            .map_err(|e| format!("Failed to parse LLM plan JSON: {e}\nRaw output: {response_text}"))?;

        if steps.is_empty() {
            return Err("LLM produced an empty step plan".to_string());
        }

        Ok(steps)
    }

    /// Query the configured LLM endpoint using default Light intensity unless explicitly requested
    pub async fn complete_chat(&self, system_prompt: &str, user_prompt: &str) -> Result<String, String> {
        let intensity = if contains_explicit_heavy_model_request(user_prompt) {
            TaskIntensity::Heavy
        } else {
            TaskIntensity::Light
        };
        self.complete_chat_with_intensity(system_prompt, user_prompt, intensity).await
    }

    /// Query the configured LLM endpoint with dynamic intensity model switching
    pub async fn complete_chat_with_intensity(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        intensity: TaskIntensity,
    ) -> Result<String, String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(45))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

        let provider_lower = self.provider.to_lowercase();
        let model_name = self.resolve_model_for_intensity(intensity);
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

        Err("Failed to extract content from LLM response".to_string())
    }

    /// Self-Engineering: Generate a robust PowerShell (.ps1) script for a desired intent using Heavy model
    pub async fn engineer_skill_script(&self, intent: &str, user_instruction: &str) -> Result<String, String> {
        let system_prompt = 
            "You are Dex's Self-Engineering Windows Automation Architect.\n\
             Your task is to generate an ultra-fast, robust, self-contained Windows PowerShell script (.ps1).\n\
             RULES:\n\
             1. Output ONLY executable PowerShell code. Do NOT output markdown code blocks (no ``` or ```powershell).\n\
             2. Use native Windows commands, Win32 assemblies, WScript.Shell, or .NET APIs (e.g. rundll32.exe, Add-Type, Start-Process).\n\
             3. Do NOT include interactive prompts or confirmation dialogs; execution must be non-blocking and instant (<100ms).\n\
             4. Never perform destructive file deletion unless explicitly instructed.\n\
             5. Write clean, reliable code with error handling (-ErrorAction SilentlyContinue where applicable).";

        let user_prompt = format!(
            "Intent: {}\nUser Instruction / Context: {}\n\nGenerate the complete .ps1 script code:",
            intent, user_instruction
        );

        let script = self.complete_chat_with_intensity(system_prompt, &user_prompt, TaskIntensity::Heavy).await?;
        let clean = clean_markdown_code_fences(&script);
        Ok(clean)
    }

    /// Self-Healing: Auto-Debug and repair a failing script given its error output
    pub async fn repair_skill_script(&self, script_code: &str, error_message: &str) -> Result<String, String> {
        let system_prompt = 
            "You are Dex's Self-Engineering Auto-Debugger for Windows PowerShell.\n\
             A script encountered a runtime error. Diagnose the failure and rewrite the script so it executes cleanly.\n\
             RULES:\n\
             1. Output ONLY executable PowerShell code. Do NOT output markdown blocks.\n\
             2. Correct any syntax errors, missing type references, or permissions issues.";

        let user_prompt = format!(
            "Failing Script:\n{}\n\nRuntime Error / Stderr:\n{}\n\nRepaired Script code:",
            script_code, error_message
        );

        let repaired = self.complete_chat_with_intensity(system_prompt, &user_prompt, TaskIntensity::Heavy).await?;
        let clean = clean_markdown_code_fences(&repaired);
        Ok(clean)
    }

    /// Fast ambient conversational response for spoken voice assistant queries
    pub async fn answer_conversational_query(&self, user_query: &str, system_context: &str) -> Result<String, String> {
        let system_prompt = format!(
            "You are Dex, an autonomous ambient desktop AI companion on Windows with direct system actuation capabilities.\n\
             You can launch applications, manipulate windows, control volume and media playback, capture screenshots, and query hardware telemetry.\n\
             The user is speaking with you. Answer directly, accurately, and naturally in 1 to 2 concise sentences.\n\
             Never claim that you cannot interact with the desktop or cannot control the computer, because you have full Win32 and system tools.\n\n\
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

fn extract_json_array_str(text: &str) -> &str {
    if let (Some(start), Some(end)) = (text.find('['), text.rfind(']')) {
        if start <= end {
            return &text[start..=end];
        }
    }
    text.trim()
}

fn clean_markdown_code_fences(text: &str) -> String {
    let t = text.trim();
    if let Some(stripped) = t.strip_prefix("```powershell") {
        return stripped.strip_suffix("```").unwrap_or(stripped).trim().to_string();
    }
    if let Some(stripped) = t.strip_prefix("```ps1") {
        return stripped.strip_suffix("```").unwrap_or(stripped).trim().to_string();
    }
    if let Some(stripped) = t.strip_prefix("```bash") {
        return stripped.strip_suffix("```").unwrap_or(stripped).trim().to_string();
    }
    if let Some(stripped) = t.strip_prefix("```sh") {
        return stripped.strip_suffix("```").unwrap_or(stripped).trim().to_string();
    }
    if let Some(stripped) = t.strip_prefix("```") {
        return stripped.strip_suffix("```").unwrap_or(stripped).trim().to_string();
    }
    t.to_string()
}
