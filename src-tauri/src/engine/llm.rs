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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskRole {
    Default,
    /// Low-latency conversational turns.
    Fast,
    Script,
    Vision,
    Research,
}

#[derive(Debug, Clone)]
pub struct LlmClient {
    pub provider: String,
    pub model: String,
    pub fast_model: String,
    pub script_model: String,
    pub vision_model: String,
    pub research_model: String,
    pub api_key: String,
    pub base_url: String,
}

/// Cap on LLM provider response bodies. Requests bound output via
/// max_tokens (≤4096), so legitimate JSON is far below this; the cap only
/// stops a misbehaving/compromised endpoint streaming unbounded bytes
/// into memory (the shared client reads until its 45s timeout).
const MAX_LLM_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

/// Read a provider JSON response with a hard byte cap.
async fn read_json_capped(resp: reqwest::Response) -> Result<Value, String> {
    let bytes = crate::native::web::read_bytes_capped(resp, MAX_LLM_RESPONSE_BYTES).await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Failed to parse response JSON: {e}"))
}

/// Read an error response body with a hard cap, truncated for display.
async fn read_error_capped(resp: reqwest::Response) -> String {
    match crate::native::web::read_bytes_capped(resp, 8192).await {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            crate::utils::truncate_str(&text, 2000).to_string()
        }
        Err(_) => String::new(),
    }
}

/// Extract concatenated text from an Anthropic Messages response.
///
/// Thinking models return a leading `{"type":"thinking"}` block, so reading
/// only `content[0].text` rejects perfectly valid responses.
fn anthropic_response_text(resp_json: &Value) -> Option<String> {
    let blocks = resp_json["content"].as_array()?;
    let text: String = blocks
        .iter()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

impl LlmClient {
    pub fn new(provider: String, model: String, api_key: String, base_url: String) -> Self {
        Self {
            provider,
            model,
            fast_model: String::new(),
            script_model: String::new(),
            vision_model: String::new(),
            research_model: String::new(),
            api_key,
            base_url,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_roles(
        provider: String,
        model: String,
        fast_model: String,
        script_model: String,
        vision_model: String,
        research_model: String,
        api_key: String,
        base_url: String,
    ) -> Self {
        Self {
            provider,
            model,
            fast_model,
            script_model,
            vision_model,
            research_model,
            api_key,
            base_url,
        }
    }

    pub fn from_settings() -> Self {
        let settings = crate::state::settings::load_settings();
        Self::with_roles(
            settings.provider,
            settings.model,
            settings.fast_model,
            settings.script_model,
            settings.vision_model,
            settings.research_model,
            settings.api_key,
            settings.base_url,
        )
    }

    pub fn is_configured(&self) -> bool {
        let p = self.provider.to_lowercase();
        if p == "ollama" {
            true // local ollama doesn't require an api key
        } else if p == "custom" || p == "local" {
            // A custom endpoint must be explicit. Accepting a bare API key
            // here used to resolve the (empty) base URL to the OpenAI
            // endpoint — shipping the user's key and prompts to a provider
            // they never selected.
            !self.base_url.trim().is_empty()
        } else {
            !self.api_key.trim().is_empty()
        }
    }

    /// Returns true if this client targets a local loopback endpoint (e.g. Ollama, LM Studio).
    pub fn is_local_endpoint(&self) -> bool {
        let p = self.provider.to_lowercase();
        let resolved = self.resolve_base_url();
        p == "ollama" || crate::utils::is_local_url(&resolved)
    }

    /// Authoritative check for whether this LLM client is both configured and permitted by `PrivacyGate`.
    /// Never mutates the user's privacy policy.
    pub fn can_dispatch(&self, gate: &crate::privacy::PrivacyGate) -> bool {
        if !self.is_configured() {
            return false;
        }
        if self.is_local_endpoint() {
            return true;
        }
        let policy = gate.get_policy();
        !policy.local_only_mode && policy.allow_cloud_egress
    }

    /// Clean and normalize any base URL (strip trailing slashes, /chat/completions, /models, etc.)
    pub fn clean_base_url(raw_url: &str) -> String {
        let mut url = raw_url.trim().to_string();
        url = url.trim_end_matches('/').to_string();
        if url.ends_with("/chat/completions") {
            url = url[..url.len() - "/chat/completions".len()].trim_end_matches('/').to_string();
        } else if url.ends_with("/completions") {
            url = url[..url.len() - "/completions".len()].trim_end_matches('/').to_string();
        } else if url.ends_with("/models") {
            url = url[..url.len() - "/models".len()].trim_end_matches('/').to_string();
        } else if url.ends_with("/messages") {
            url = url[..url.len() - "/messages".len()].trim_end_matches('/').to_string();
        }
        url
    }

    /// Clean model name for provider specific constraints (e.g. remove groq/ or models/ prefix).
    /// Deliberately never substitutes a *different* model: a user-selected model
    /// ID reaches the provider exactly as chosen, so a stale/unavailable
    /// selection surfaces as a provider error instead of silently changing.
    pub fn clean_model_name_for_provider(provider: &str, base_url: &str, model: &str) -> String {
        let p = provider.to_lowercase();
        let b = base_url.to_lowercase();
        let m = model.trim().to_string();

        if p == "groq" || b.contains("groq.com") {
            if let Some(stripped) = m.strip_prefix("groq/") {
                return stripped.to_string();
            }
        } else if p == "gemini" || b.contains("googleapis.com") {
            if let Some(stripped) = m.strip_prefix("models/") {
                return stripped.to_string();
            }
        }
        m
    }

    /// Resolve effective base URL for current provider
    pub fn resolve_base_url(&self) -> String {
        // Groq-key reroute must also fire when a preset xAI base URL was
        // saved by the provider switch (the common case): the empty-URL
        // arm below never sees it, and the key would leak to api.x.ai on
        // the chat path even though model discovery reroutes it.
        {
            let p = self.provider.to_lowercase();
            if (p == "grok" || p == "xai") && self.api_key.trim().starts_with("gsk_") {
                let host = self
                    .base_url
                    .split("://")
                    .nth(1)
                    .unwrap_or(&self.base_url)
                    .split(['/', '?', '#'])
                    .next()
                    .unwrap_or("")
                    .rsplit('@')
                    .next()
                    .unwrap_or("")
                    .trim_start_matches('[')
                    .split(']')
                    .next()
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if host != "groq.com" && host != "api.groq.com" {
                    return Self::clean_base_url("https://api.groq.com/openai/v1");
                }
            }
        }
        let raw = if !self.base_url.trim().is_empty() {
            self.base_url.clone()
        } else {
            match self.provider.to_lowercase().as_str() {
                "openrouter" => "https://openrouter.ai/api/v1".to_string(),
                "nvidia" => "https://integrate.api.nvidia.com/v1".to_string(),
                // A Groq key (`gsk_…`) pasted while the xAI/Grok provider is
                // selected must never be sent to api.x.ai. Model discovery
                // already reroutes this case to Groq — do the same here so
                // the chat/completions path cannot leak the key to xAI.
                "grok" | "xai" if self.api_key.starts_with("gsk_") => {
                    "https://api.groq.com/openai/v1".to_string()
                }
                "grok" | "xai" => "https://api.x.ai/v1".to_string(),
                "groq" => "https://api.groq.com/openai/v1".to_string(),
                "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai".to_string(),
                "deepseek" => "https://api.deepseek.com/v1".to_string(),
                "ollama" => "http://localhost:11434/v1".to_string(),
                "anthropic" => "https://api.anthropic.com/v1".to_string(),
                // Never fall back to a cloud default for a custom/local
                // provider: with no explicit endpoint the request would go
                // to api.openai.com together with the key the user pasted
                // for their own proxy.
                "custom" | "local" => String::new(),
                _ => "https://api.openai.com/v1".to_string(),
            }
        };
        Self::clean_base_url(&raw)
    }

    /// Resolve default model slug if empty
    pub fn resolve_model(&self) -> String {
        self.resolve_model_for_intensity(TaskIntensity::Light)
    }

    /// Resolve role-based model (Default, Fast, Script, Vision, Research).
    /// A non-empty role selection is used verbatim — never replaced. Provider
    /// defaults apply only when the role was never assigned.
    pub fn resolve_model_for_role(&self, role: TaskRole) -> String {
        let raw = match role {
            TaskRole::Fast if !self.fast_model.trim().is_empty() => self.fast_model.trim().to_string(),
            TaskRole::Fast => self.resolve_model_for_intensity(TaskIntensity::Light),
            TaskRole::Script if !self.script_model.trim().is_empty() => self.script_model.trim().to_string(),
            TaskRole::Vision if !self.vision_model.trim().is_empty() => self.vision_model.trim().to_string(),
            TaskRole::Research if !self.research_model.trim().is_empty() => self.research_model.trim().to_string(),
            TaskRole::Script => self.resolve_model_for_intensity(TaskIntensity::Heavy),
            TaskRole::Vision => match self.provider.to_lowercase().as_str() {
                "openrouter" => "google/gemini-2.0-flash-exp:free".to_string(),
                "nvidia" => "nvidia/neva-22b".to_string(),
                "groq" => "llama-3.2-11b-vision-preview".to_string(),
                "grok" | "xai" => "grok-2-vision-1212".to_string(),
                "gemini" => "gemini-2.0-flash".to_string(),
                "anthropic" => "claude-3-5-sonnet-20241022".to_string(),
                // Never send an OpenAI slug to other providers' endpoints:
                // fall back to the provider's own primary model.
                _ => self.resolve_model_for_intensity(TaskIntensity::Light),
            },
            TaskRole::Research => self.resolve_model_for_intensity(TaskIntensity::Heavy),
            TaskRole::Default => self.resolve_model_for_intensity(TaskIntensity::Light),
        };
        Self::clean_model_name_for_provider(&self.provider, &self.base_url, &raw)
    }

    /// Resolve model slug based on task intensity (Light vs Heavy dynamic switching).
    /// User selections always win verbatim; a provider default is used only
    /// when the corresponding role has no selection at all.
    pub fn resolve_model_for_intensity(&self, intensity: TaskIntensity) -> String {
        let selected = match intensity {
            TaskIntensity::Heavy => {
                if !self.script_model.trim().is_empty() {
                    self.script_model.trim().to_string()
                } else {
                    self.model.trim().to_string()
                }
            }
            TaskIntensity::Light => self.model.trim().to_string(),
        };

        let raw = if !selected.is_empty() {
            selected
        } else if self.provider.to_lowercase() == "groq"
            || self.base_url.contains("groq.com")
            || ((self.provider.to_lowercase() == "grok" || self.provider.to_lowercase() == "xai")
                && self.api_key.trim().starts_with("gsk_"))
        {
            // Endpoint resolves to Groq (incl. the grok+gsk_ mismatch state):
            // its default must be a Groq model, not an xAI slug.
            "llama-3.3-70b-versatile".to_string()
        } else {
            match self.provider.to_lowercase().as_str() {
                "openrouter" => if intensity == TaskIntensity::Heavy { "anthropic/claude-3.5-sonnet".to_string() } else { "meta-llama/llama-3.3-70b-instruct".to_string() },
                "nvidia" => "meta/llama-3.3-70b-instruct".to_string(),
                "groq" => "llama-3.3-70b-versatile".to_string(),
                "grok" | "xai" => "grok-2".to_string(),
                "gemini" => "gemini-2.0-flash".to_string(),
                "deepseek" => if intensity == TaskIntensity::Heavy { "deepseek-reasoner".to_string() } else { "deepseek-chat".to_string() },
                "anthropic" => "claude-3-5-sonnet-20241022".to_string(),
                "ollama" => "llama3:8b".to_string(),
                _ => "gpt-4o-mini".to_string(),
            }
        };

        Self::clean_model_name_for_provider(&self.provider, &self.base_url, &raw)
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

/// Evaluates task intensity dynamically using Laya System 1 decision engine
pub async fn evaluate_intensity_with_laya(prompt: &str, laya_engine: &crate::engine::LayaEngine) -> TaskIntensity {
    if contains_explicit_heavy_model_request(prompt) {
        return TaskIntensity::Heavy;
    }
    let (is_heavy, conf) = laya_engine.evaluate_task_intensity(prompt).await;
    if is_heavy && conf >= laya_engine.confidence_threshold {
        TaskIntensity::Heavy
    } else {
        TaskIntensity::Light
    }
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
        let messages = vec![
            json!({ "role": "system", "content": system_prompt }),
            json!({ "role": "user", "content": user_prompt }),
        ];
        self.complete_messages_with_intensity(&messages, intensity).await
    }

    /// Query the configured LLM endpoint with an arbitrary multi-turn conversation (for ReAct agent loops)
    pub async fn complete_messages_with_intensity(
        &self,
        messages: &[Value],
        intensity: TaskIntensity,
    ) -> Result<String, String> {
        let model_name = self.resolve_model_for_intensity(intensity);
        self.complete_messages_with_model(messages, &model_name).await
    }

    /// Query an explicit model ID exactly as given (connection tests, role
    /// assignments). The reported model in any error is the one actually sent.
    pub async fn complete_messages_with_model(
        &self,
        messages: &[Value],
        model_name: &str,
    ) -> Result<String, String> {
        let client = crate::utils::shared_http_client();

        let provider_lower = self.provider.to_lowercase();
        let base_url = self.resolve_base_url();
        if base_url.trim().is_empty() {
            // Custom/local provider without an endpoint: fail with a clear
            // message instead of building a request against an empty URL
            // (which would previously resolve to a cloud default).
            return Err(format!(
                "No endpoint configured for provider '{}'. Set a base URL (for example http://localhost:1234/v1) in Settings.",
                self.provider
            ));
        }

        // Enforce Authoritative Privacy Gate & Outbound Data Egress Policy
        let gate = crate::privacy::PrivacyGate::shared();
        let payload_sample = messages
            .iter()
            .filter_map(|m| m["content"].as_str())
            .collect::<Vec<_>>()
            .join("\n");

        gate.validate_egress(&payload_sample, &base_url)
            .map_err(|e| format!("Privacy policy blocked outbound LLM request: {e}"))?;

        if provider_lower == "anthropic" {
            let url = format!("{base_url}/messages");
            let mut system_text = String::new();
            let mut non_system_messages = Vec::new();

            for m in messages {
                if m["role"].as_str() == Some("system") {
                    if let Some(content) = m["content"].as_str() {
                        if !system_text.is_empty() {
                            system_text.push_str("\n\n");
                        }
                        system_text.push_str(content);
                    }
                } else {
                    non_system_messages.push(m.clone());
                }
            }

            let body = json!({
                "model": model_name,
                "max_tokens": 2048,
                "system": system_text,
                "messages": non_system_messages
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
                let err_body = read_error_capped(resp).await;
                return Err(format!("Anthropic returned HTTP {status}: {err_body}"));
            }

            let resp_json: Value = read_json_capped(resp).await?;
            if let Some(text) = anthropic_response_text(&resp_json) {
                return Ok(text);
            }
            return Err("Unexpected Anthropic response structure".to_string());
        }

        // Standard OpenAI-compatible format (Grok, Groq, Gemini, DeepSeek, OpenAI, NVIDIA NIM, Ollama)
        let url = format!("{base_url}/chat/completions");
        let lower_m = model_name.to_lowercase();
        let is_reasoning_model = lower_m.starts_with("o1")
            || lower_m.starts_with("o3")
            || lower_m.contains("/o1")
            || lower_m.contains("/o3")
            || lower_m.contains("reasoner")
            || lower_m.contains("deepseek-r1")
            || lower_m.contains("/r1");

        let body = if is_reasoning_model {
            json!({
                "model": model_name,
                "messages": messages,
                "max_completion_tokens": 4096
            })
        } else {
            json!({
                "model": model_name,
                "messages": messages,
                "temperature": 0.2,
                "max_tokens": 4096
            })
        };

        let mut req = client.post(&url).json(&body);
        if !self.api_key.trim().is_empty() {
            req = req.header("Authorization", format!("Bearer {}", self.api_key.trim()));
        }
        if self.provider.to_lowercase() == "openrouter" || base_url.contains("openrouter.ai") {
            req = req.header("HTTP-Referer", "https://dex.local")
                     .header("X-Title", "Dex");
        }

        let resp = req.send().await.map_err(|e| format!("LLM request to {} failed: {e}", url))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = read_error_capped(resp).await;
            return Err(format!("LLM provider ({}) model '{}' returned HTTP {status}: {err_body}", self.provider, model_name));
        }

        let resp_json: Value = read_json_capped(resp).await?;
        if let Some(text) = resp_json["choices"][0]["message"]["content"].as_str() {
            return Ok(text.to_string());
        }

        Err(format!("Failed to extract message content from {} response: {resp_json}", self.provider))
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

        // Dispatch through the Fast role (falls back to Light/primary when
        // unassigned) so assigning a fast model in Settings actually speeds
        // up spoken conversational answers.
        let model_name = self.resolve_model_for_role(TaskRole::Fast);
        let messages = vec![
            json!({ "role": "system", "content": system_prompt }),
            json!({ "role": "user", "content": user_query }),
        ];
        self.complete_messages_with_model(&messages, &model_name).await
    }

    /// Analyze an image using the active Vision model
    pub async fn complete_vision(&self, prompt: &str, base64_jpeg: &str) -> Result<String, String> {
        let client = crate::utils::shared_http_client();

        let model_name = self.resolve_model_for_role(TaskRole::Vision);
        let base_url = self.resolve_base_url();
        if base_url.trim().is_empty() {
            return Err(format!(
                "No endpoint configured for provider '{}'. Set a base URL (for example http://localhost:1234/v1) in Settings.",
                self.provider
            ));
        }

        // Enforce Privacy Gate for Vision
        let gate = crate::privacy::PrivacyGate::shared();
        gate.validate_egress(prompt, &base_url)
            .map_err(|e| format!("Privacy policy blocked outbound Vision request: {e}"))?;

        if self.provider.to_lowercase() == "anthropic" {
            let url = format!("{base_url}/messages");
            let body = json!({
                "model": model_name,
                "max_tokens": 1024,
                "messages": [
                    {
                        "role": "user",
                        "content": [
                            {
                                "type": "image",
                                "source": {
                                    "type": "base64",
                                    "media_type": "image/jpeg",
                                    "data": base64_jpeg
                                }
                            },
                            {
                                "type": "text",
                                "text": prompt
                            }
                        ]
                    }
                ]
            });

            let resp = client
                .post(&url)
                .header("anthropic-version", "2023-06-01")
                .header("x-api-key", &self.api_key)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Anthropic vision request failed: {e}"))?;

            if !resp.status().is_success() {
                let status = resp.status();
                let err_body = read_error_capped(resp).await;
                return Err(format!("Anthropic vision returned HTTP {status}: {err_body}"));
            }

            let resp_json: Value = read_json_capped(resp).await?;
            if let Some(text) = anthropic_response_text(&resp_json) {
                return Ok(text);
            }
            return Err("Unexpected Anthropic response structure".to_string());
        }

        // Standard OpenAI-compatible multimodal endpoint (Groq, OpenRouter, Gemini, OpenAI, xAI)
        let url = format!("{base_url}/chat/completions");
        let lower_m = model_name.to_lowercase();
        let is_reasoning = lower_m.starts_with("o1")
            || lower_m.starts_with("o3")
            || lower_m.contains("/o1")
            || lower_m.contains("/o3")
            || lower_m.contains("reasoner")
            || lower_m.contains("deepseek-r1")
            || lower_m.contains("/r1");

        let mut body = json!({
            "model": model_name,
            "messages": [
                {
                    "role": "user",
                    "content": [
                        {
                            "type": "text",
                            "text": prompt
                        },
                        {
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:image/jpeg;base64,{}", base64_jpeg)
                            }
                        }
                    ]
                }
            ]
        });

        if is_reasoning {
            body["max_completion_tokens"] = json!(2048);
        } else {
            body["max_tokens"] = json!(1024);
            body["temperature"] = json!(0.1);
        }

        let mut req = client.post(&url).json(&body);
        if !self.api_key.trim().is_empty() {
            req = req.header("Authorization", format!("Bearer {}", self.api_key.trim()));
        }
        if self.provider.to_lowercase() == "openrouter" {
            req = req.header("HTTP-Referer", "https://dex.local")
                     .header("X-Title", "Dex");
        }

        let resp = req.send().await.map_err(|e| format!("Vision request to {} failed: {e}", url))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = read_error_capped(resp).await;
            return Err(format!("Vision provider ({}) returned HTTP {status}: {err_body}", self.provider));
        }

        let resp_json: Value = read_json_capped(resp).await?;
        if let Some(text) = resp_json["choices"][0]["message"]["content"].as_str() {
            return Ok(text.to_string());
        }

        Err("Failed to extract content from Vision model response".to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_provider_without_endpoint_never_resolves_to_a_cloud_url() {
        let client = LlmClient::new(
            "custom".to_string(),
            "my-model".to_string(),
            "sk-user-pasted-key".to_string(),
            String::new(),
        );
        assert_eq!(
            client.resolve_base_url(),
            "",
            "a custom provider without a base URL must not fall back to api.openai.com"
        );
        assert!(
            !client.is_configured(),
            "a custom provider without an endpoint is not configured"
        );
    }

    #[test]
    fn custom_provider_with_explicit_endpoint_is_usable() {
        let client = LlmClient::new(
            "custom".to_string(),
            "my-model".to_string(),
            String::new(),
            "http://localhost:1234/v1".to_string(),
        );
        assert_eq!(client.resolve_base_url(), "http://localhost:1234/v1");
        assert!(client.is_configured());
        assert!(
            client.is_local_endpoint(),
            "a loopback custom endpoint must be treated as local"
        );
    }

    #[test]
    fn known_cloud_providers_keep_their_documented_endpoint() {
        let openai = LlmClient::new(
            "openai".to_string(),
            "gpt-4o-mini".to_string(),
            "sk-test".to_string(),
            String::new(),
        );
        assert_eq!(openai.resolve_base_url(), "https://api.openai.com/v1");
        assert!(openai.is_configured());
    }

    #[test]
    fn a_groq_key_under_the_xai_provider_is_never_sent_to_xai() {
        // Model discovery already reroutes `gsk_…` keys to Groq; the chat
        // path must agree, or the credential leaks to api.x.ai.
        for provider in ["grok", "xai"] {
            let client = LlmClient::new(
                provider.to_string(),
                "llama-3.3-70b-versatile".to_string(),
                "gsk_testvalue".to_string(),
                String::new(),
            );
            assert_eq!(
                client.resolve_base_url(),
                "https://api.groq.com/openai/v1",
                "provider {provider} must route gsk_ keys to Groq"
            );
        }
        // A real xAI key still goes to xAI.
        let xai = LlmClient::new(
            "xai".to_string(),
            "grok-2".to_string(),
            "xai-test".to_string(),
            String::new(),
        );
        assert_eq!(xai.resolve_base_url(), "https://api.x.ai/v1");
    }

    #[test]
    fn groq_key_reroutes_even_with_preset_xai_base_url() {
        // Provider switching in Settings saves the xAI endpoint into
        // base_url; the reroute must not depend on the URL being empty.
        for preset in [
            "https://api.x.ai/v1",
            "https://api.x.ai/v1/chat/completions",
            "https://groq.com.evil.example/v1",
            "http://localhost:11434/v1",
        ] {
            let client = LlmClient::new(
                "grok".to_string(),
                "llama-3.3-70b-versatile".to_string(),
                "gsk_testvalue".to_string(),
                preset.to_string(),
            );
            assert_eq!(
                client.resolve_base_url(),
                "https://api.groq.com/openai/v1",
                "preset {preset:?} must not receive a gsk_ key"
            );
        }
        // An explicit Groq endpoint is respected as-is.
        let groq = LlmClient::new(
            "grok".to_string(),
            "llama-3.3-70b-versatile".to_string(),
            "gsk_testvalue".to_string(),
            "https://api.groq.com/openai/v1".to_string(),
        );
        assert_eq!(groq.resolve_base_url(), "https://api.groq.com/openai/v1");
    }
}
