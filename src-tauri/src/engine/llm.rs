//! Local Holo3.1-4B LLM Client (llama.cpp `llama-server` on `127.0.0.1`)
//!
//! Dex runs a single local multimodal model: Holo3.1-4B via `llama-server`
//! OpenAI-compatible HTTP API on `127.0.0.1`. No cloud LLM providers or API keys.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum LlmToolResponse {
    ToolCall {
        id: String,
        name: String,
        arguments: Value,
        thought: String,
    },
    FinalAnswer {
        thought: String,
        content: String,
    },
    Invalid {
        raw: String,
        reason: String,
    },
}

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

    /// Call local `llama-server` with OpenAI-compatible `tools` definitions
    /// (`--jinja`) and parse either structured `tool_calls` or Holo3.1-4B
    /// `<tool_call><function=...><parameter=...>` XML fallback.
    pub async fn complete_with_tools(
        &self,
        messages: &[Value],
        openai_tools: &[Value],
    ) -> Result<LlmToolResponse, String> {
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
        let mut body = json!({
            "model": self.resolve_model(),
            "messages": messages,
            "temperature": 0.2,
            "max_tokens": 2048
        });
        if !openai_tools.is_empty() {
            body["tools"] = Value::Array(openai_tools.to_vec());
            body["tool_choice"] = json!("auto");
        }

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
        Ok(parse_holo_tool_response(&resp_json))
    }

    /// Stream chat completions via SSE (`stream: true`) with cancellation support.
    /// Calls `on_delta` for each streamed text fragment and returns the assembled text.
    /// Falls back cleanly if the server returns a non-streaming JSON completion.
    pub async fn stream_chat_with_callback<F>(
        &self,
        messages: &[Value],
        cancel_flag: &std::sync::atomic::AtomicBool,
        mut on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str),
    {
        use futures_util::StreamExt;
        use std::sync::atomic::Ordering;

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
            "model": self.resolve_model(),
            "messages": messages,
            "temperature": 0.2,
            "max_tokens": 2048,
            "stream": true
        });

        let client = crate::utils::shared_http_client();
        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Local llama-server stream request to {url} failed: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = read_error_capped(resp).await;
            return Err(format!("Local llama-server returned HTTP {status}: {err_body}"));
        }

        let is_sse = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_ascii_lowercase().contains("text/event-stream"))
            .unwrap_or(false);

        if !is_sse {
            let resp_json: Value = read_json_capped(resp).await?;
            if let Some(text) = resp_json["choices"][0]["message"]["content"].as_str() {
                on_delta(text);
                return Ok(text.to_string());
            }
            return Err("Failed to extract content from non-streaming response".to_string());
        }

        let mut stream = resp.bytes_stream();
        let mut buffer = String::new();
        let mut assembled = String::new();

        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::SeqCst) {
                return Err("Stream cancelled by user".to_string());
            }
            let bytes = chunk_res.map_err(|e| format!("SSE stream read error: {e}"))?;
            buffer.push_str(&String::from_utf8_lossy(&bytes));

            while let Some(nl_idx) = buffer.find('\n') {
                let line = buffer[..nl_idx].trim().to_string();
                buffer.drain(..=nl_idx);
                if line.is_empty() || line.starts_with(':') {
                    continue;
                }
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data == "[DONE]" {
                    return Ok(assembled);
                }
                if let Ok(parsed) = serde_json::from_str::<Value>(data) {
                    if let Some(delta) = parsed["choices"][0]["delta"]["content"].as_str() {
                        if !delta.is_empty() {
                            assembled.push_str(delta);
                            on_delta(delta);
                        }
                    }
                }
            }
        }

        if cancel_flag.load(Ordering::SeqCst) {
            return Err("Stream cancelled by user".to_string());
        }
        Ok(assembled)
    }
}

fn split_think_block(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let Some(start) = trimmed.find("<think>") {
        if let Some(end_rel) = trimmed[start + 7..].find("</think>") {
            let end = start + 7 + end_rel;
            let thought = trimmed[start + 7..end].trim().to_string();
            let rest = format!(
                "{}{}",
                trimmed[..start].trim(),
                trimmed[end + 8..].trim()
            );
            return (thought, rest.trim().to_string());
        }
    }
    (String::new(), trimmed.to_string())
}

fn parse_xml_param_value(raw: &str) -> Value {
    let s = raw.trim();
    if s.is_empty() {
        return Value::String(String::new());
    }
    if s.starts_with('{')
        || s.starts_with('[')
        || s == "true"
        || s == "false"
        || s == "null"
        || s.parse::<i64>().is_ok()
        || s.parse::<f64>().is_ok()
    {
        if let Ok(parsed) = serde_json::from_str::<Value>(s) {
            return parsed;
        }
    }
    Value::String(s.to_string())
}

/// Parse an OpenAI `/v1/chat/completions` JSON response from `llama-server`
/// running Holo3.1-4B (supporting native `message.tool_calls` and Holo3.1 XML
/// `<tool_call><function=NAME><parameter=K>V</parameter></function></tool_call>`).
pub fn parse_holo_tool_response(resp_json: &Value) -> LlmToolResponse {
    let msg = &resp_json["choices"][0]["message"];
    let raw_content = msg["content"].as_str().unwrap_or("");
    let (thought, rest) = split_think_block(raw_content);

    if let Some(tool_calls) = msg["tool_calls"].as_array() {
        if let Some(tc) = tool_calls.first() {
            let id = tc["id"].as_str().unwrap_or("call_0").to_string();
            let name = tc["function"]["name"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string();
            if name.is_empty() {
                return LlmToolResponse::Invalid {
                    raw: tc.to_string(),
                    reason: "tool_calls entry missing function.name".to_string(),
                };
            }
            let args_val = match &tc["function"]["arguments"] {
                Value::String(s) => {
                    let s_trimmed = s.trim();
                    if s_trimmed.is_empty() {
                        json!({})
                    } else {
                        match serde_json::from_str::<Value>(s_trimmed) {
                            Ok(v) => v,
                            Err(e) => {
                                return LlmToolResponse::Invalid {
                                    raw: s.clone(),
                                    reason: format!("Invalid JSON in tool_calls arguments: {e}"),
                                };
                            }
                        }
                    }
                }
                Value::Object(obj) => Value::Object(obj.clone()),
                Value::Null => json!({}),
                other => other.clone(),
            };
            return LlmToolResponse::ToolCall {
                id,
                name,
                arguments: args_val,
                thought,
            };
        }
    }

    // Holo3.1 XML tool-call fallback:
    // <tool_call><function=NAME><parameter=PARAM>VALUE</parameter></function></tool_call>
    if let Some(tc_start) = rest.find("<tool_call>") {
        let Some(tc_end_rel) = rest[tc_start + 11..].find("</tool_call>") else {
            return LlmToolResponse::Invalid {
                raw: rest,
                reason: "Unclosed <tool_call> block".to_string(),
            };
        };
        let block = &rest[tc_start + 11..tc_start + 11 + tc_end_rel];
        let Some(fn_start) = block.find("<function=") else {
            return LlmToolResponse::Invalid {
                raw: rest,
                reason: "Missing <function=...> inside <tool_call>".to_string(),
            };
        };
        let after_eq = &block[fn_start + 10..];
        let Some(gt_pos) = after_eq.find('>') else {
            return LlmToolResponse::Invalid {
                raw: rest,
                reason: "Malformed <function=...> tag".to_string(),
            };
        };
        let fn_name = after_eq[..gt_pos].trim().to_string();
        if fn_name.is_empty() {
            return LlmToolResponse::Invalid {
                raw: rest,
                reason: "Empty function name in <tool_call>".to_string(),
            };
        }

        let body_end = after_eq[gt_pos + 1..]
            .find("</function>")
            .map(|p| gt_pos + 1 + p)
            .unwrap_or(after_eq.len());
        let mut cursor = &after_eq[gt_pos + 1..body_end];
        let mut map = serde_json::Map::new();
        while let Some(p_start) = cursor.find("<parameter=") {
            let p_after = &cursor[p_start + 11..];
            let Some(p_gt) = p_after.find('>') else {
                break;
            };
            let key = p_after[..p_gt].trim().to_string();
            let val_area = &p_after[p_gt + 1..];
            let Some(p_end) = val_area.find("</parameter>") else {
                return LlmToolResponse::Invalid {
                    raw: rest,
                    reason: format!("Unclosed <parameter={key}> tag"),
                };
            };
            let val_str = &val_area[..p_end];
            if !key.is_empty() {
                map.insert(key, parse_xml_param_value(val_str));
            }
            cursor = &val_area[p_end + 12..];
        }

        return LlmToolResponse::ToolCall {
            id: "call_holo_xml_0".to_string(),
            name: fn_name,
            arguments: Value::Object(map),
            thought,
        };
    }

    if !rest.is_empty() {
        return LlmToolResponse::FinalAnswer {
            thought,
            content: rest,
        };
    }

    LlmToolResponse::Invalid {
        raw: resp_json.to_string(),
        reason: "Empty assistant message with no tool_calls".to_string(),
    }
}

/// Validate parsed tool arguments against a tool's JSON `input_schema`.
pub fn validate_tool_arguments(schema: &Value, args: &Value) -> Result<(), String> {
    validate_value_against_schema(schema, args, "")
}

fn validate_value_against_schema(schema: &Value, val: &Value, path: &str) -> Result<(), String> {
    let label = if path.is_empty() { "Tool arguments" } else { path };

    if let Some(expected_type) = schema.get("type").and_then(|t| t.as_str()) {
        let valid = match expected_type {
            "string" => val.is_string(),
            "integer" => val.is_i64() || val.is_u64(),
            "number" => val.is_number(),
            "boolean" => val.is_boolean(),
            "array" => val.is_array(),
            "object" => val.is_object(),
            "null" => val.is_null(),
            _ => true,
        };
        if !valid {
            return Err(format!("{label} expected type '{expected_type}', got {val}"));
        }
    }

    if let Some(allowed) = schema.get("enum").and_then(|e| e.as_array()) {
        if !allowed.iter().any(|candidate| candidate == val) {
            return Err(format!("{label} must be one of {allowed:?}, got {val}"));
        }
    }

    if let Some(s) = val.as_str() {
        let len = s.chars().count();
        if let Some(min_len) = schema.get("minLength").and_then(|v| v.as_u64()) {
            if (len as u64) < min_len {
                return Err(format!("{label} length {len} is less than minLength {min_len}"));
            }
        }
        if let Some(max_len) = schema.get("maxLength").and_then(|v| v.as_u64()) {
            if (len as u64) > max_len {
                return Err(format!("{label} length {len} exceeds maxLength {max_len}"));
            }
        }
    }

    if let Some(num) = val.as_f64() {
        if let Some(min) = schema.get("minimum").and_then(|v| v.as_f64()) {
            if num < min {
                return Err(format!("{label} value {num} is less than minimum {min}"));
            }
        }
        if let Some(max) = schema.get("maximum").and_then(|v| v.as_f64()) {
            if num > max {
                return Err(format!("{label} value {num} exceeds maximum {max}"));
            }
        }
    }

    if let Some(arr) = val.as_array() {
        if let Some(item_schema) = schema.get("items") {
            for (idx, item) in arr.iter().enumerate() {
                let item_path = format!("{label}[{idx}]");
                validate_value_against_schema(item_schema, item, &item_path)?;
            }
        }
    }

    if let Some(obj) = val.as_object() {
        if let Some(required) = schema.get("required").and_then(|r| r.as_array()) {
            for req in required {
                if let Some(key) = req.as_str() {
                    match obj.get(key) {
                        None | Some(Value::Null) => {
                            return Err(format!("Missing required parameter '{key}'"));
                        }
                        _ => {}
                    }
                }
            }
        }

        if let Some(props) = schema.get("properties").and_then(|p| p.as_object()) {
            for (key, prop_val) in obj {
                if prop_val.is_null() {
                    continue;
                }
                if let Some(prop_schema) = props.get(key) {
                    let next_path = if path.is_empty() {
                        format!("Parameter '{key}'")
                    } else {
                        format!("{path}.{key}")
                    };
                    validate_value_against_schema(prop_schema, prop_val, &next_path)?;
                }
            }
        }
    }

    Ok(())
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

    #[test]
    fn parse_holo_native_tool_calls_and_xml_fallback() {
        let native_resp = json!({
            "choices": [{
                "message": {
                    "content": "<think>Need to launch Spotify</think>",
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": {
                            "name": "launch_app",
                            "arguments": "{\"app_name\":\"Spotify\"}"
                        }
                    }]
                }
            }]
        });
        match parse_holo_tool_response(&native_resp) {
            LlmToolResponse::ToolCall { id, name, arguments, thought } => {
                assert_eq!(id, "call_1");
                assert_eq!(name, "launch_app");
                assert_eq!(arguments["app_name"], "Spotify");
                assert_eq!(thought, "Need to launch Spotify");
            }
            other => panic!("Expected ToolCall, got {other:?}"),
        }

        let xml_resp = json!({
            "choices": [{
                "message": {
                    "content": "<think>Click button</think><tool_call><function=computer><parameter=action>left_click</parameter><parameter=coordinate>[500, 250]</parameter></function></tool_call>"
                }
            }]
        });
        match parse_holo_tool_response(&xml_resp) {
            LlmToolResponse::ToolCall { name, arguments, thought, .. } => {
                assert_eq!(name, "computer");
                assert_eq!(thought, "Click button");
                assert_eq!(arguments["action"], "left_click");
                assert_eq!(arguments["coordinate"], json!([500, 250]));
            }
            other => panic!("Expected XML ToolCall, got {other:?}"),
        }
    }

    #[test]
    fn validate_tool_arguments_enforces_required_and_types() {
        let schema = json!({
            "type": "object",
            "properties": {
                "app_name": { "type": "string" },
                "wait_ms": { "type": "integer" }
            },
            "required": ["app_name"]
        });

        assert!(validate_tool_arguments(&schema, &json!({ "app_name": "Notepad" })).is_ok());
        assert!(validate_tool_arguments(&schema, &json!({})).is_err());
        assert!(validate_tool_arguments(&schema, &json!({ "app_name": 123 })).is_err());
        assert!(validate_tool_arguments(&schema, &json!({ "app_name": "Notepad", "wait_ms": "fast" })).is_err());

        let rich_schema = json!({
            "type": "object",
            "required": ["mode", "tags"],
            "properties": {
                "mode": { "type": "string", "enum": ["fast", "safe"] },
                "retries": { "type": "integer", "minimum": 1, "maximum": 3 },
                "label": { "type": "string", "minLength": 2, "maxLength": 5 },
                "tags": { "type": "array", "items": { "type": "string" } },
                "meta": {
                    "type": "object",
                    "required": ["owner"],
                    "properties": { "owner": { "type": "string" } }
                }
            }
        });
        assert!(validate_tool_arguments(&rich_schema, &json!({
            "mode": "safe",
            "retries": 2,
            "label": "ok",
            "tags": ["a", "b"],
            "meta": { "owner": "dex" }
        })).is_ok());
        assert!(validate_tool_arguments(&rich_schema, &json!({ "mode": "invalid", "tags": [] })).is_err());
        assert!(validate_tool_arguments(&rich_schema, &json!({ "mode": "fast", "retries": 9, "tags": [] })).is_err());
        assert!(validate_tool_arguments(&rich_schema, &json!({ "mode": "fast", "label": "x", "tags": [] })).is_err());
        assert!(validate_tool_arguments(&rich_schema, &json!({ "mode": "fast", "tags": [123] })).is_err());
        assert!(validate_tool_arguments(&rich_schema, &json!({ "mode": "fast", "tags": [], "meta": {} })).is_err());
    }

    #[tokio::test]
    async fn stream_and_tool_call_against_fake_model_server() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;
        use std::sync::atomic::AtomicBool;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { break };
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 { continue; }
                let req = String::from_utf8_lossy(&buf[..n]);
                if req.contains("\"stream\":true") {
                    let body = concat!(
                        "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n",
                        "data: {\"choices\":[{\"delta\":{\"content\":\"Dex\"}}]}\n\n",
                        "data: [DONE]\n\n"
                    );
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                } else {
                    let body = json!({
                        "choices": [{
                            "message": {
                                "content": "",
                                "tool_calls": [{
                                    "id": "call_fake_1",
                                    "type": "function",
                                    "function": { "name": "get_system_stats", "arguments": "{}" }
                                }]
                            }
                        }]
                    }).to_string();
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                }
            }
        });

        let client = LlmClient::new(
            "llama-server".to_string(),
            "Holo3.1-4B".to_string(),
            String::new(),
            format!("http://{addr}/v1"),
        );

        let cancel = AtomicBool::new(false);
        let mut chunks = Vec::new();
        let assembled = client
            .stream_chat_with_callback(
                &[json!({ "role": "user", "content": "Say hi" })],
                &cancel,
                |d| chunks.push(d.to_string()),
            )
            .await
            .unwrap();
        assert_eq!(assembled, "Hello Dex");
        assert_eq!(chunks, vec!["Hello ", "Dex"]);

        let pre_cancel = AtomicBool::new(true);
        let cancel_err = client
            .stream_chat_with_callback(
                &[json!({ "role": "user", "content": "Say hi" })],
                &pre_cancel,
                |_| {},
            )
            .await
            .unwrap_err();
        assert!(cancel_err.to_lowercase().contains("cancel"));

        match client
            .complete_with_tools(
                &[json!({ "role": "user", "content": "Check stats" })],
                &[json!({ "type": "function", "function": { "name": "get_system_stats", "parameters": { "type": "object" } } })],
            )
            .await
            .unwrap()
        {
            LlmToolResponse::ToolCall { name, .. } => assert_eq!(name, "get_system_stats"),
            other => panic!("Expected ToolCall from fake server, got {other:?}"),
        }
    }
}
