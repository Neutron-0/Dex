//! Local Holo3.1-4B LLM Client (llama.cpp `llama-server` on `127.0.0.1`)
//!
//! Dex runs a single local multimodal model: Holo3.1-4B via `llama-server`
//! OpenAI-compatible HTTP API on `127.0.0.1`. No cloud LLM providers or API keys.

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
    Light,
    Heavy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskRole {
    Default,
    Fast,
    Script,
    Vision,
    Research,
}

#[derive(Debug, Clone)]
pub struct LlmClient {
    pub provider: String,
    pub model: String,
    pub base_url: String,
}

const MAX_LLM_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

async fn read_json_capped(resp: reqwest::Response) -> Result<Value, String> {
    let bytes = crate::native::web::read_bytes_capped(resp, MAX_LLM_RESPONSE_BYTES).await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Failed to parse response JSON: {e}"))
}

async fn read_error_capped(resp: reqwest::Response) -> String {
    match crate::native::web::read_bytes_capped(resp, 8192).await {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            crate::utils::truncate_str(&text, 2000).to_string()
        }
        Err(_) => String::new(),
    }
}

pub fn contains_explicit_heavy_model_request(prompt: &str) -> bool {
    prompt.to_lowercase().contains("use heavy model")
}

impl LlmClient {
    pub fn new(provider: String, model: String, _api_key: String, base_url: String) -> Self {
        let model = if model.trim().is_empty() {
            "Holo3.1-4B".to_string()
        } else {
            model
        };
        let base_url = if base_url.trim().is_empty() {
            "http://127.0.0.1:8080/v1".to_string()
        } else {
            Self::clean_base_url(&base_url)
        };
        Self {
            provider: if provider.trim().is_empty() {
                "llama-server".to_string()
            } else {
                provider
            },
            model,
            base_url,
        }
    }

    pub fn from_settings() -> Self {
        let settings = crate::state::settings::load_settings();
        Self::from_settings_obj(&settings)
    }

    pub fn from_settings_obj(settings: &crate::state::settings::AppSettings) -> Self {
        Self::new(
            "llama-server".to_string(),
            settings.model.clone(),
            String::new(),
            settings.effective_base_url(),
        )
    }

    pub fn is_configured(&self) -> bool {
        crate::utils::is_local_url(&self.resolve_base_url())
    }

    pub fn is_local_endpoint(&self) -> bool {
        crate::utils::is_local_url(&self.resolve_base_url())
    }

    pub fn can_dispatch(&self, gate: &crate::privacy::PrivacyGate) -> bool {
        let _ = gate;
        self.is_configured()
    }

    pub fn clean_base_url(raw_url: &str) -> String {
        let mut url = raw_url.trim().trim_end_matches('/').to_string();
        for suffix in ["/chat/completions", "/completions", "/models"] {
            if let Some(stripped) = url.strip_suffix(suffix) {
                url = stripped.trim_end_matches('/').to_string();
                break;
            }
        }
        url
    }

    pub fn resolve_base_url(&self) -> String {
        Self::clean_base_url(&self.base_url)
    }

    pub fn resolve_model(&self) -> String {
        if self.model.trim().is_empty() {
            "Holo3.1-4B".to_string()
        } else {
            self.model.trim().to_string()
        }
    }

    pub fn resolve_model_for_intensity(&self, _intensity: TaskIntensity) -> String {
        self.resolve_model()
    }

    pub fn resolve_model_for_role(&self, _role: TaskRole) -> String {
        self.resolve_model()
    }

    /// Generate a structured execution plan for a goal.
    pub async fn generate_plan(
        &self,
        goal: &str,
        available_tools: &[(&str, &str)],
        context_summary: &str,
    ) -> Result<Vec<PlanStepDto>, String> {
        let system_prompt = format!(
            "You are Dex, a local Windows desktop assistant powered by Holo3.1-4B.\n\
             Decompose the user's goal into 1 to 3 concrete execution steps.\n\n\
             AVAILABLE TOOLS:\n{}\n\n\
             SYSTEM CONTEXT:\n{}\n\n\
             Respond with a valid JSON array of step objects (no markdown fences). Each step has:\n\
             - \"intent\": string\n\
             - \"thought\": string\n\
             - \"tool_name\": string or null\n\
             - \"tool_args\": object or null\n\
             - \"requires_approval\": boolean",
            available_tools
                .iter()
                .map(|(name, desc)| format!("- {name}: {desc}"))
                .collect::<Vec<_>>()
                .join("\n"),
            if context_summary.is_empty() {
                "No active window context"
            } else {
                context_summary
            }
        );

        let response_text = self
            .complete_chat(&system_prompt, &format!("User Goal: {goal}"))
            .await?;
        let clean_json = extract_json_array_str(&response_text);
        let steps: Vec<PlanStepDto> = serde_json::from_str(clean_json)
            .map_err(|e| format!("Failed to parse LLM plan JSON: {e}\nRaw output: {response_text}"))?;

        if steps.is_empty() {
            return Err("LLM produced an empty step plan".to_string());
        }
        Ok(steps)
    }

    pub async fn complete_chat(&self, system_prompt: &str, user_prompt: &str) -> Result<String, String> {
        self.complete_chat_with_intensity(system_prompt, user_prompt, TaskIntensity::Light)
            .await
    }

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
        self.complete_messages_with_intensity(&messages, intensity)
            .await
    }

    pub async fn complete_messages_with_intensity(
        &self,
        messages: &[Value],
        intensity: TaskIntensity,
    ) -> Result<String, String> {
        let model_name = self.resolve_model_for_intensity(intensity);
        self.complete_messages_with_model(messages, &model_name).await
    }

    pub async fn complete_messages_with_model(
        &self,
        messages: &[Value],
        model_name: &str,
    ) -> Result<String, String> {
        let base_url = self.resolve_base_url();
        if !crate::utils::is_local_url(&base_url) {
            return Err(format!(
                "Refusing non-local LLM endpoint '{base_url}': Dex only connects to local llama-server on 127.0.0.1."
            ));
        }

        let gate = crate::privacy::PrivacyGate::shared();
        let payload_sample = messages
            .iter()
            .filter_map(|m| m["content"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        gate.validate_egress(&payload_sample, &base_url)
            .map_err(|e| format!("Privacy policy blocked LLM request: {e}"))?;

        let url = format!("{base_url}/chat/completions");
        let body = json!({
            "model": model_name,
            "messages": messages,
            "temperature": 0.2,
            "max_tokens": 2048
        });

        let client = crate::utils::shared_http_client();
        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Local llama-server request to {url} failed: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = read_error_capped(resp).await;
            return Err(format!("Local llama-server returned HTTP {status}: {err_body}"));
        }

        let resp_json: Value = read_json_capped(resp).await?;
        if let Some(text) = resp_json["choices"][0]["message"]["content"].as_str() {
            return Ok(text.to_string());
        }

        Err(format!("Failed to extract message content from llama-server response: {resp_json}"))
    }

    pub async fn engineer_skill_script(&self, intent: &str, user_instruction: &str) -> Result<String, String> {
        let system_prompt =
            "You are Dex's Self-Engineering Windows Automation Architect.\n\
             Generate an executable Windows PowerShell script (.ps1) with NO markdown fences.\n\
             Use native Windows commands or .NET APIs, non-blocking, with -ErrorAction SilentlyContinue.";
        let user_prompt = format!(
            "Intent: {intent}\nUser Instruction / Context: {user_instruction}\n\nGenerate the complete .ps1 script code:"
        );
        let script = self
            .complete_chat_with_intensity(system_prompt, &user_prompt, TaskIntensity::Heavy)
            .await?;
        Ok(clean_markdown_code_fences(&script))
    }

    pub async fn repair_skill_script(&self, script_code: &str, error_message: &str) -> Result<String, String> {
        let system_prompt =
            "You are Dex's Self-Engineering Auto-Debugger for Windows PowerShell.\n\
             Diagnose the failure and rewrite the .ps1 script with NO markdown fences.";
        let user_prompt = format!(
            "Failing Script:\n{script_code}\n\nRuntime Error:\n{error_message}\n\nRepaired Script code:"
        );
        let repaired = self
            .complete_chat_with_intensity(system_prompt, &user_prompt, TaskIntensity::Heavy)
            .await?;
        Ok(clean_markdown_code_fences(&repaired))
    }

    pub async fn answer_conversational_query(&self, user_query: &str, system_context: &str) -> Result<String, String> {
        let system_prompt = format!(
            "You are Dex, a local Windows desktop assistant.\n\
             Answer directly and concisely in 1 to 2 sentences suitable for spoken output.\n\n\
             CURRENT SYSTEM CONTEXT:\n{}",
            if system_context.is_empty() {
                "No extra context."
            } else {
                system_context
            }
        );
        let messages = vec![
            json!({ "role": "system", "content": system_prompt }),
            json!({ "role": "user", "content": user_query }),
        ];
        self.complete_messages_with_model(&messages, &self.resolve_model())
            .await
    }

    pub async fn complete_vision(&self, prompt: &str, base64_jpeg: &str) -> Result<String, String> {
        let base_url = self.resolve_base_url();
        if !crate::utils::is_local_url(&base_url) {
            return Err(format!(
                "Refusing non-local Vision endpoint '{base_url}': Dex only connects to local llama-server on 127.0.0.1."
            ));
        }

        let gate = crate::privacy::PrivacyGate::shared();
        gate.validate_egress(prompt, &base_url)
            .map_err(|e| format!("Privacy policy blocked Vision request: {e}"))?;

        let url = format!("{base_url}/chat/completions");
        let body = json!({
            "model": self.resolve_model(),
            "messages": [
                {
                    "role": "user",
                    "content": [
                        { "type": "text", "text": prompt },
                        {
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:image/jpeg;base64,{base64_jpeg}")
                            }
                        }
                    ]
                }
            ],
            "max_tokens": 1024,
            "temperature": 0.1
        });

        let client = crate::utils::shared_http_client();
        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Local llama-server vision request to {url} failed: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = read_error_capped(resp).await;
            return Err(format!("Local llama-server vision returned HTTP {status}: {err_body}"));
        }

        let resp_json: Value = read_json_capped(resp).await?;
        if let Some(text) = resp_json["choices"][0]["message"]["content"].as_str() {
            return Ok(text.to_string());
        }

        Err("Failed to extract content from Vision model response".to_string())
    }

    pub async fn test_connection(&self) -> Result<String, String> {
        let model = self.resolve_model();
        let prompt = "Respond with 'Dex connected successfully.' and nothing else.";
        let res = self.complete_chat("You are Dex assistant verification.", prompt).await?;
        Ok(format!("Connected to local llama-server ({model}): {}", res.trim()))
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
    for prefix in ["```powershell", "```ps1", "```bash", "```sh", "```"] {
        if let Some(stripped) = t.strip_prefix(prefix) {
            return stripped.strip_suffix("```").unwrap_or(stripped).trim().to_string();
        }
    }
    t.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_local_endpoint_is_rejected_by_local_only_llm_client() {
        let cloud = LlmClient::new(
            "llama-server".to_string(),
            "Holo3.1-4B".to_string(),
            String::new(),
            "https://api.openai.com/v1".to_string(),
        );
        assert!(!cloud.is_local_endpoint());
        assert!(!cloud.is_configured());

        let local = LlmClient::new(
            "llama-server".to_string(),
            "Holo3.1-4B".to_string(),
            String::new(),
            "http://127.0.0.1:8080/v1".to_string(),
        );
        assert!(local.is_local_endpoint());
        assert!(local.is_configured());
        assert_eq!(local.resolve_model(), "Holo3.1-4B");
    }
}
