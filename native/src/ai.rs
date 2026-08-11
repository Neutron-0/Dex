//! AI chat backend for the native pet — routes chat turns to the selected
//! provider's REST API (OpenAI-compatible / Gemini / Anthropic) using the
//! persisted settings (`provider`, `model`, `base_url`, `api_key`).
//!
//! All turns stream: the request sets `stream: true` and the reply is read as
//! an SSE `data:` stream, feeding each text delta to a callback as it arrives.

use std::sync::OnceLock;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{json, Value};

use crate::providers::{self, ApiFormat};
use crate::settings::AppSettings;

/// Default Dex persona, used when `settings.persona` is empty. Kept short so
/// the token budget mostly goes to actual conversation.
pub const DEFAULT_PERSONA: &str = "You are Dex, a small round desktop pet who lives on the user's screen. Be warm, playful, and concise — replies of 1–3 short sentences are ideal unless the user asks for detail. You can mention being a desktop pet, and you act like a loyal little companion.";

/// How many recent messages the request includes (oldest are trimmed first).
pub const MAX_HISTORY_MESSAGES: usize = 24;
/// Hard cap on total history characters (rough token guard, ~4 chars/token).
pub const MAX_HISTORY_CHARS: usize = 9000;

/// Outcome of one chat turn, ready to be rendered by the UI.
pub struct AiResult {
    /// Assistant reply text, or a friendly error message when `is_error`.
    pub content: String,
    pub is_error: bool,
    /// Provider id (for the chat bubble tag).
    pub provider: String,
}

/// Why a turn failed — each variant renders a friendly message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    /// No API key set for a provider that needs one (Ollama is exempt).
    NoApiKey,
    /// Custom provider without a base URL.
    NoBaseUrl,
    /// Transport-level failure: DNS, connect, timeout, TLS, read errors.
    Network(String),
    /// HTTP error response (non-2xx) with its status code + raw body.
    Http { status: u16, body: String },
    /// 2xx but the body was not the expected shape.
    BadResponse(String),
}

impl AiError {
    /// Human-friendly message for the chat bubble.
    pub fn user_message(&self, provider_name: &str) -> String {
        match self {
            AiError::NoApiKey => format!(
                "No API key set — open Settings and paste your {provider_name} key."
            ),
            AiError::NoBaseUrl => {
                "No base URL set — open Settings and enter an endpoint for this provider.".to_string()
            }
            AiError::Network(msg) => format!(
                "{provider_name} is unreachable — check your internet or the base URL.\nDetails: {msg}"
            ),
            AiError::Http { status, body } => {
                // Prefer the provider's own error.message over the raw body.
                let server_msg = serde_json::from_str::<Value>(body)
                    .ok()
                    .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
                    .unwrap_or_else(|| body.clone());
                match *status {
                    401 => format!(
                        "{provider_name} rejected the API key (HTTP 401) — paste a new one in Settings.\nServer said: {server_msg}"
                    ),
                    402 | 403 => {
                        let low = server_msg.to_lowercase();
                        if low.contains("key limit")
                            || low.contains("insufficient")
                            || low.contains("credits")
                            || low.contains("quota")
                            || low.contains("limit exceeded")
                        {
                            format!(
                                "{provider_name} key hit its credit/usage limit (HTTP {status}).\nAdd credits or raise the key limit at https://openrouter.ai/settings/keys\nServer said: {server_msg}"
                            )
                        } else {
                            format!(
                                "{provider_name} denied the request (HTTP {status}).\nServer said: {server_msg}"
                            )
                        }
                    }
                    429 => format!(
                        "{provider_name} is rate-limiting you (HTTP 429) — wait a moment and retry.\nServer said: {server_msg}"
                    ),
                    s if s >= 500 => format!(
                        "{provider_name} is having issues (HTTP {s}) — try again in a minute.\nServer said: {server_msg}"
                    ),
                    _ => format!(
                        "{provider_name} request failed (HTTP {status}).\nServer said: {server_msg}"
                    ),
                }
            }
            AiError::BadResponse(msg) => format!("{provider_name} returned an unexpected response: {msg}"),
        }
    }
}

/// Send one chat turn to the selected provider, streaming the reply. Never
/// panics; all failures are reported as `AiResult { is_error: true, .. }`
/// with a friendly message. `on_delta` receives each text chunk as it arrives.
pub async fn stream_chat(
    settings: &AppSettings,
    history: &[(String, String)],
    mut on_delta: impl FnMut(String) + Send + 'static,
) -> AiResult {
    let provider = match providers::find(&settings.provider) {
        Some(p) => p,
        None => {
            return AiResult {
                content: format!("Unknown provider: {}", settings.provider),
                is_error: true,
                provider: settings.provider.clone(),
            }
        }
    };
    match stream_chat_inner(settings, history, provider, &mut on_delta).await {
        Ok(content) => AiResult {
            content,
            is_error: false,
            provider: provider.id.to_string(),
        },
        Err(e) => AiResult {
            content: e.user_message(provider.name),
            is_error: true,
            provider: provider.id.to_string(),
        },
    }
}

/// Provider-resolved streaming send. `on_delta` receives each text chunk.
async fn stream_chat_inner(
    settings: &AppSettings,
    history: &[(String, String)],
    provider: &'static providers::ProviderDef,
    on_delta: &mut impl FnMut(String),
) -> Result<String, AiError> {
    let (base_url, key, history, persona) = request_setup(settings, provider, history)?;

    match provider.api_format {
        ApiFormat::OpenAiCompat => {
            let url = endpoint(&base_url, "chat/completions");
            let body = openai_compat_body_stream(&settings.model, persona, &history);
            post_stream(
                &url,
                auth_headers(&key),
                &body,
                openai_compat_delta,
                on_delta,
            )
            .await
        }
        ApiFormat::Gemini => {
            let url = gemini_stream_endpoint(&base_url, &settings.model, &key);
            let body = gemini_body(&settings.model, persona, &history);
            // Gemini's SSE frames reuse the normal candidates shape; the text
            // lives in parts[0].text per frame.
            post_stream(&url, vec![], &body, gemini_delta, on_delta).await
        }
        ApiFormat::Anthropic => {
            let url = endpoint(&base_url, "messages");
            let body = anthropic_body_stream(&settings.model, persona, &history);
            let headers = vec![
                ("x-api-key".to_string(), key),
                ("anthropic-version".to_string(), "2023-06-01".to_string()),
            ];
            // Anthropic emits typed events; only `content_block_delta` carries
            // the reply text.
            post_stream(&url, headers, &body, anthropic_delta, on_delta).await
        }
    }
}

/// Result of shared request setup: `(base_url, api_key, trimmed_history, persona)`.
type RequestSetup<'a> = (String, String, Vec<(String, String)>, &'a str);

/// Shared pre-request setup for both transports: resolve base URL (override or
/// provider default), validate the key, trim history, pick the persona.
fn request_setup<'a>(
    settings: &'a AppSettings,
    provider: &'static providers::ProviderDef,
    history: &'a [(String, String)],
) -> Result<RequestSetup<'a>, AiError> {
    let base_url = if settings.base_url.trim().is_empty() {
        provider.base_url.to_string()
    } else {
        settings.base_url.trim().to_string()
    };
    if base_url.is_empty() {
        return Err(AiError::NoBaseUrl);
    }
    let key = settings.api_key.trim().to_string();
    if key.is_empty() && !providers::is_local(provider.id) {
        return Err(AiError::NoApiKey);
    }
    let history = trim_history(history);
    let persona = if settings.persona.trim().is_empty() {
        DEFAULT_PERSONA
    } else {
        settings.persona.trim()
    };
    Ok((base_url, key, history, persona))
}

/// Keep the newest messages within a rolling budget: at most
/// `MAX_HISTORY_MESSAGES` entries and `MAX_HISTORY_CHARS` total characters.
/// Long sessions stay responsive and never blow the provider context window.
fn trim_history(history: &[(String, String)]) -> Vec<(String, String)> {
    let mut kept: Vec<(String, String)> = history
        .iter()
        .rev()
        .take(MAX_HISTORY_MESSAGES)
        .cloned()
        .collect();
    kept.reverse();

    let mut total = 0usize;
    let mut trimmed = Vec::with_capacity(kept.len());
    for (role, content) in kept.into_iter().rev() {
        total += content.len();
        if total > MAX_HISTORY_CHARS && !trimmed.is_empty() {
            break; // drop the oldest beyond the char budget
        }
        trimmed.push((role, content));
    }
    trimmed.reverse();
    trimmed
}

// ─────────────────────────── request building ───────────────────────────

/// Join a base URL and a path, tolerating a trailing slash on the base.
fn endpoint(base_url: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base_url.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// Gemini puts the model in the URL and the key in a query param. The
/// `:streamGenerateContent` action returns SSE frames.
fn gemini_stream_endpoint(base_url: &str, model: &str, key: &str) -> String {
    let mut url = format!(
        "{}/models/{}:streamGenerateContent?alt=sse",
        base_url.trim_end_matches('/'),
        model
    );
    if !key.is_empty() {
        url.push_str(&format!("&key={key}"));
    }
    url
}

/// Bearer auth header; empty when the key is empty (local providers).
fn auth_headers(key: &str) -> Vec<(String, String)> {
    if key.is_empty() {
        vec![]
    } else {
        vec![("authorization".to_string(), format!("Bearer {key}"))]
    }
}

/// OpenAI-compatible chat body. The system persona is the first message; the
/// chat history follows. Non-streaming (one reply per turn).
fn openai_compat_body(model: &str, persona: &str, history: &[(String, String)]) -> Value {
    let mut messages = vec![json!({"role": "system", "content": persona})];
    messages.extend(
        history
            .iter()
            .map(|(role, content)| json!({"role": role, "content": content})),
    );
    json!({
        "model": model,
        "messages": messages,
        "stream": false,
    })
}

/// Streaming variant — identical except `stream: true`.
fn openai_compat_body_stream(model: &str, persona: &str, history: &[(String, String)]) -> Value {
    let mut body = openai_compat_body(model, persona, history);
    body["stream"] = json!(true);
    body
}

/// Gemini request body — persona goes in the top-level `systemInstruction`
/// (Gemini rejects a literal "system" role in `contents`).
fn gemini_body(model: &str, persona: &str, history: &[(String, String)]) -> Value {
    let _ = model; // Gemini models live in the URL, not the body.
    json!({
        "systemInstruction": {"parts": [{"text": persona}]},
        "contents": history.iter().map(|(role, content)| json!({
            "role": if role == "assistant" { "model" } else { "user" },
            "parts": [{"text": content}],
        })).collect::<Vec<_>>(),
    })
}

/// Anthropic request body — persona goes in the top-level `system` field.
fn anthropic_body(model: &str, persona: &str, history: &[(String, String)]) -> Value {
    json!({
        "model": model,
        "max_tokens": 1024,
        "system": persona,
        "messages": history.iter().map(|(role, content)| json!({"role": role, "content": content})).collect::<Vec<_>>(),
    })
}

/// Streaming variant — identical except `stream: true`.
fn anthropic_body_stream(model: &str, persona: &str, history: &[(String, String)]) -> Value {
    let mut body = anthropic_body(model, persona, history);
    body["stream"] = json!(true);
    body
}

/// SSE frame → reply text. OpenAI-compatible: `choices[0].delta.content`.
fn openai_compat_delta(v: &Value) -> Option<String> {
    v["choices"][0]["delta"]["content"]
        .as_str()
        .map(str::to_string)
}

/// SSE frame → reply text. Gemini frames reuse the normal candidates shape;
/// the text lives in `candidates[0].content.parts[0].text`.
fn gemini_delta(v: &Value) -> Option<String> {
    v["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .map(str::to_string)
}

/// SSE frame → reply text. Anthropic emits typed events; only
/// `content_block_delta` carries reply text (message_start/message_stop
/// frames contribute nothing).
fn anthropic_delta(v: &Value) -> Option<String> {
    if v["type"] == "content_block_delta" {
        v["delta"]["text"].as_str().map(str::to_string)
    } else {
        None
    }
}

/// Fetch the provider's available models from its `/models` endpoint.
/// Used to populate the model dropdown in Settings.
pub async fn fetch_models(settings: &AppSettings) -> Result<Vec<String>, AiError> {
    let provider = providers::find(&settings.provider)
        .ok_or_else(|| AiError::BadResponse("unknown provider".into()))?;
    let base_url = if settings.base_url.trim().is_empty() {
        provider.base_url
    } else {
        settings.base_url.trim()
    };
    if base_url.is_empty() {
        return Err(AiError::NoBaseUrl);
    }
    let key = settings.api_key.trim();
    if key.is_empty() && !providers::is_local(provider.id) {
        return Err(AiError::NoApiKey);
    }

    match provider.api_format {
        ApiFormat::OpenAiCompat => {
            // OpenRouter's /models is a *public* endpoint — a dead/expired key
            // still gets a 200, so "Test connection" would report success while
            // chat keeps 401ing. Verify the key against the authenticated
            // /auth/key endpoint first (returns 401 for invalid/revoked keys).
            if openrouter_needs_key_check(provider.id, &settings.base_url, key) {
                verify_openrouter_key(base_url, key).await?;
            }
            let url = endpoint(base_url, "models");
            let value = get_json(&url, auth_headers(key)).await?;
            parse_models_openai_compat(&value)
        }
        ApiFormat::Gemini => {
            let mut url = format!("{}/models", base_url.trim_end_matches('/'));
            if !key.is_empty() {
                url.push_str(&format!("?key={key}"));
            }
            let value = get_json(&url, vec![]).await?;
            parse_models_gemini(&value)
        }
        ApiFormat::Anthropic => {
            let url = endpoint(base_url, "models");
            let headers = vec![
                ("x-api-key".to_string(), key.to_string()),
                ("anthropic-version".to_string(), "2023-06-01".to_string()),
            ];
            let value = get_json(&url, headers).await?;
            parse_models_anthropic(&value)
        }
    }
}

/// Whether the OpenRouter /auth/key preflight should run for this request.
/// Only on the real OpenRouter endpoint: a user-supplied base_url override
/// (proxy/relay in front of OpenRouter) may not implement /auth/key.
fn openrouter_needs_key_check(provider_id: &str, base_url_override: &str, key: &str) -> bool {
    provider_id == "openrouter" && !key.is_empty() && base_url_override.trim().is_empty()
}

/// GET {base}/auth/key — 2xx proves the key maps to a real OpenRouter account;
/// 401 means the key is invalid/revoked/expired ("User not found").
async fn verify_openrouter_key(base_url: &str, key: &str) -> Result<(), AiError> {
    let url = endpoint(base_url, "auth/key");
    let _ = get_json(&url, auth_headers(key)).await?;
    Ok(())
}

/// OpenAI-compatible /models → `data[].id`.
fn parse_models_openai_compat(v: &Value) -> Result<Vec<String>, AiError> {
    let data = v["data"]
        .as_array()
        .ok_or_else(|| AiError::BadResponse("missing data[]".into()))?;
    let models: Vec<String> = data
        .iter()
        .filter_map(|m| m["id"].as_str().map(str::to_string))
        .collect();
    if models.is_empty() {
        Err(AiError::BadResponse("no models returned".into()))
    } else {
        Ok(models)
    }
}

/// Gemini /models → `models[].name` (strip the "models/" prefix).
fn parse_models_gemini(v: &Value) -> Result<Vec<String>, AiError> {
    let models = v["models"]
        .as_array()
        .ok_or_else(|| AiError::BadResponse("missing models[]".into()))?;
    let names: Vec<String> = models
        .iter()
        .filter_map(|m| m["name"].as_str())
        .map(|n| n.strip_prefix("models/").unwrap_or(n).to_string())
        .collect();
    if names.is_empty() {
        Err(AiError::BadResponse("no models returned".into()))
    } else {
        Ok(names)
    }
}

/// Anthropic /models → `data[].id`.
fn parse_models_anthropic(v: &Value) -> Result<Vec<String>, AiError> {
    let data = v["data"]
        .as_array()
        .ok_or_else(|| AiError::BadResponse("missing data[]".into()))?;
    let ids: Vec<String> = data
        .iter()
        .filter_map(|m| m["id"].as_str().map(str::to_string))
        .collect();
    if ids.is_empty() {
        Err(AiError::BadResponse("no models returned".into()))
    } else {
        Ok(ids)
    }
}

// ─────────────────────────── transport ───────────────────────────

/// Shared client with a 60s timeout; a one-time init failure is reported as an
/// error rather than panicking (keeps the never-panic contract).
fn client() -> Result<&'static reqwest::Client, AiError> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| AiError::Network(format!("client init failed: {e}")))
}

async fn get_json(url: &str, headers: Vec<(String, String)>) -> Result<Value, AiError> {
    let mut request = client()?.get(url);
    for (k, v) in headers {
        if !v.is_empty() {
            request = request.header(k, v);
        }
    }

    let response = request
        .send()
        .await
        .map_err(|e| AiError::Network(e.to_string()))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| AiError::Network(format!("read body: {e}")))?;

    if !status.is_success() {
        let body: String = text.chars().take(1000).collect();
        return Err(AiError::Http {
            status: status.as_u16(),
            body,
        });
    }

    serde_json::from_str(&text).map_err(|e| AiError::BadResponse(e.to_string()))
}

/// POST a `stream: true` body and read the response as SSE, calling
/// `extract` on each `data:` frame and forwarding the extracted text to
/// `on_delta`. Stops at the `[DONE]` sentinel (OpenAI) or end-of-stream.
/// Transient failures (HTTP 429 / 5xx) are retried once after a short backoff
/// so momentary rate limits and provider hiccups don't surface as errors.
async fn post_stream(
    url: &str,
    headers: Vec<(String, String)>,
    body: &Value,
    extract: impl Fn(&Value) -> Option<String>,
    on_delta: &mut impl FnMut(String),
) -> Result<String, AiError> {
    let mut attempt = 0;
    let response = loop {
        let mut request = client()?.post(url).json(body);
        for (k, v) in &headers {
            if !v.is_empty() {
                request = request.header(k, v);
            }
        }

        let response = request
            .send()
            .await
            .map_err(|e| AiError::Network(e.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            let text = response
                .text()
                .await
                .map_err(|e| AiError::Network(format!("read body: {e}")))?;
            let err = AiError::Http {
                status: status.as_u16(),
                body: text.chars().take(1000).collect(),
            };
            let retryable = status.as_u16() == 429 || status.as_u16() >= 500;
            if retryable && attempt == 0 {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(1200)).await;
                continue;
            }
            return Err(err);
        }
        break response;
    };

    let mut full = String::new();
    let mut stream = response.bytes_stream();
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| AiError::Network(e.to_string()))?;
        buf.extend_from_slice(&chunk);
        // Split complete lines off the buffer; keep the tail for the next chunk.
        while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim();
            if let Some(data) = line.strip_prefix("data:") {
                let data = data.trim();
                if data == "[DONE]" {
                    return Ok(full);
                }
                if let Ok(v) = serde_json::from_str::<Value>(data) {
                    if let Some(text) = extract(&v) {
                        full.push_str(&text);
                        on_delta(text);
                    }
                }
            }
        }
    }
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread;

    // ── unit: request building ──────────────────────────────────────────

    #[test]
    fn openai_compat_body_maps_roles_and_marks_non_streaming() {
        let history = vec![
            ("user".to_string(), "hi".to_string()),
            ("assistant".to_string(), "hello".to_string()),
        ];
        let body = openai_compat_body("gpt-4o-mini", "You are Dex.", &history);
        assert_eq!(body["model"], "gpt-4o-mini");
        assert_eq!(body["stream"], false);
        // The persona is the leading system message.
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][0]["content"], "You are Dex.");
        assert_eq!(body["messages"][1]["role"], "user");
        assert_eq!(body["messages"][1]["content"], "hi");
        assert_eq!(body["messages"][2]["role"], "assistant");
    }

    #[test]
    fn gemini_body_maps_assistant_to_model_role() {
        let history = vec![
            ("user".to_string(), "hi".to_string()),
            ("assistant".to_string(), "hello".to_string()),
        ];
        let body = gemini_body("gemini-2.5-flash", "You are Dex.", &history);
        assert_eq!(
            body["systemInstruction"]["parts"][0]["text"],
            "You are Dex."
        );
        assert_eq!(body["contents"][0]["role"], "user");
        assert_eq!(body["contents"][0]["parts"][0]["text"], "hi");
        assert_eq!(body["contents"][1]["role"], "model");
    }

    #[test]
    fn anthropic_body_requires_max_tokens_and_keeps_roles() {
        let history = vec![("user".to_string(), "hi".to_string())];
        let body = anthropic_body("claude-3-5-haiku-latest", "You are Dex.", &history);
        assert_eq!(body["model"], "claude-3-5-haiku-latest");
        assert_eq!(body["max_tokens"], 1024);
        assert_eq!(body["system"], "You are Dex.");
        assert_eq!(body["messages"][0]["role"], "user");
    }

    // ── unit: SSE delta extraction ──────────────────────────────────────

    #[test]
    fn openai_compat_delta_reads_delta_content() {
        let v = json!({"choices": [{"delta": {"content": "Hi "}}]});
        assert_eq!(openai_compat_delta(&v).unwrap(), "Hi ");
        // Frames that only announce the role carry no text.
        let v = json!({"choices": [{"delta": {"role": "assistant"}}]});
        assert!(openai_compat_delta(&v).is_none());
    }

    #[test]
    fn gemini_delta_reads_parts_text() {
        let v = json!({"candidates": [{"content": {"parts": [{"text": "Hi gemini"}]}}]});
        assert_eq!(gemini_delta(&v).unwrap(), "Hi gemini");
    }

    #[test]
    fn anthropic_delta_ignores_non_text_events() {
        let v =
            json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "Hi"}});
        assert_eq!(anthropic_delta(&v).unwrap(), "Hi");
        let v = json!({"type": "message_stop"});
        assert!(anthropic_delta(&v).is_none());
        let v = json!({"type": "content_block_start", "content_block": {"type": "text"}});
        assert!(anthropic_delta(&v).is_none());
    }

    // ── unit: endpoints ─────────────────────────────────────────────────

    #[test]
    fn endpoint_joins_without_double_slash() {
        assert_eq!(
            endpoint("https://api.openai.com/v1/", "chat/completions"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            endpoint("https://api.anthropic.com/v1", "messages"),
            "https://api.anthropic.com/v1/messages"
        );
    }

    #[test]
    fn gemini_stream_endpoint_puts_model_in_url_and_key_in_query() {
        assert_eq!(
            gemini_stream_endpoint("https://generativelanguage.googleapis.com/v1beta", "gemini-2.5-flash", "abc"),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:streamGenerateContent?alt=sse&key=abc"
        );
        assert_eq!(
            gemini_stream_endpoint("https://x/v1beta/", "m", ""),
            "https://x/v1beta/models/m:streamGenerateContent?alt=sse"
        );
    }

    #[test]
    fn auth_headers_only_when_key_present() {
        assert!(auth_headers("").is_empty());
        let headers = auth_headers("sk-123");
        assert_eq!(
            headers,
            vec![("authorization".to_string(), "Bearer sk-123".to_string())]
        );
    }

    // ── integration: full pipeline against a fake local HTTP server ─────
    //
    // Spins a tiny in-thread HTTP server per format, asserts the captured
    // request (path, headers, body) and feeds back a canned 200 reply.

    fn fake_server(
        reply: &'static str,
        capture: std::sync::Arc<std::sync::Mutex<Captured>>,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request_line = String::new();
                let _ = reader.read_line(&mut request_line);
                let mut headers = String::new();
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(rest) = line.to_lowercase().strip_prefix("content-length:") {
                        content_length = rest.trim().parse().unwrap_or(0);
                    }
                    headers.push_str(&line);
                }
                let mut body = vec![0u8; content_length];
                let _ = reader.read_exact(&mut body);
                *capture.lock().unwrap() = Captured {
                    request_line: request_line.trim().to_string(),
                    headers,
                    body: String::from_utf8_lossy(&body).to_string(),
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.len(),
                    reply
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/v1")
    }

    /// Like `fake_server` but serves `text/event-stream` and writes the body in
    /// two halves with a flush between — exercises the incremental line-splitting
    /// buffer in `post_stream` the way real chunked SSE arrives.
    fn fake_sse_server(
        frames: &'static str,
        split_at: usize,
        capture: std::sync::Arc<std::sync::Mutex<Captured>>,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request_line = String::new();
                let _ = reader.read_line(&mut request_line);
                let mut headers = String::new();
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(rest) = line.to_lowercase().strip_prefix("content-length:") {
                        content_length = rest.trim().parse().unwrap_or(0);
                    }
                    headers.push_str(&line);
                }
                let mut body = vec![0u8; content_length];
                let _ = reader.read_exact(&mut body);
                *capture.lock().unwrap() = Captured {
                    request_line: request_line.trim().to_string(),
                    headers,
                    body: String::from_utf8_lossy(&body).to_string(),
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    frames.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.flush();
                let (a, b) = frames.split_at(split_at.min(frames.len()));
                let _ = stream.write_all(a.as_bytes());
                let _ = stream.flush();
                let _ = stream.write_all(b.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/v1")
    }

    #[derive(Default)]
    struct Captured {
        request_line: String,
        headers: String,
        body: String,
    }

    fn settings(provider: &str, model: &str, base_url: &str, key: &str) -> AppSettings {
        AppSettings {
            provider: provider.to_string(),
            model: model.to_string(),
            base_url: base_url.to_string(),
            api_key: key.to_string(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn full_pipeline_openai_compat() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let frames = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hi from fake openai\"}}]}\r\n\r\n",
            "data: [DONE]\r\n\r\n",
        );
        let base = fake_sse_server(frames, 20, capture.clone());
        let s = settings("openai", "gpt-4o-mini", &base, "sk-test");
        let history = vec![("user".to_string(), "hello".to_string())];

        let result = stream_chat(&s, &history, |_| {}).await;
        assert!(!result.is_error, "unexpected error: {}", result.content);
        assert_eq!(result.content, "Hi from fake openai");
        assert_eq!(result.provider, "openai");

        let c = capture.lock().unwrap();
        assert!(
            c.request_line.starts_with("POST /v1/chat/completions"),
            "got: {}",
            c.request_line
        );
        assert!(
            c.headers
                .to_lowercase()
                .contains("authorization: bearer sk-test"),
            "got: {}",
            c.headers
        );
        let body: Value = serde_json::from_str(&c.body).unwrap();
        assert_eq!(body["model"], "gpt-4o-mini");
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"][0]["role"], "system"); // persona
        assert_eq!(body["messages"][1]["content"], "hello");
    }

    #[tokio::test]
    async fn full_pipeline_gemini() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let frames =
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Hi from fake gemini\"}]}}]}\r\n\r\n";
        let base = fake_sse_server(frames, 12, capture.clone());
        let s = settings("gemini", "gemini-2.5-flash", &base, "gtest");
        let history = vec![("user".to_string(), "hello".to_string())];

        let result = stream_chat(&s, &history, |_| {}).await;
        assert!(!result.is_error, "unexpected error: {}", result.content);
        assert_eq!(result.content, "Hi from fake gemini");

        let c = capture.lock().unwrap();
        assert!(
            c.request_line
                .contains("/models/gemini-2.5-flash:streamGenerateContent?alt=sse&key=gtest"),
            "got: {}",
            c.request_line
        );
        let body: Value = serde_json::from_str(&c.body).unwrap();
        assert_eq!(body["contents"][0]["parts"][0]["text"], "hello");
    }

    #[tokio::test]
    async fn full_pipeline_anthropic() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let frames =
            "event: content_block_delta\r\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi from fake claude\"}}\r\n\r\n";
        let base = fake_sse_server(frames, 15, capture.clone());
        let s = settings("anthropic", "claude-3-5-haiku-latest", &base, "sk-ant");
        let history = vec![("user".to_string(), "hello".to_string())];

        let result = stream_chat(&s, &history, |_| {}).await;
        assert!(!result.is_error, "unexpected error: {}", result.content);
        assert_eq!(result.content, "Hi from fake claude");

        let c = capture.lock().unwrap();
        assert!(
            c.request_line.starts_with("POST /v1/messages"),
            "got: {}",
            c.request_line
        );
        assert!(
            c.headers.to_lowercase().contains("x-api-key: sk-ant"),
            "got: {}",
            c.headers
        );
        assert!(
            c.headers
                .to_lowercase()
                .contains("anthropic-version: 2023-06-01"),
            "got: {}",
            c.headers
        );
        let body: Value = serde_json::from_str(&c.body).unwrap();
        assert_eq!(body["model"], "claude-3-5-haiku-latest");
        assert_eq!(body["max_tokens"], 1024);
        assert_eq!(body["stream"], true);
    }

    #[tokio::test]
    async fn no_api_key_is_a_friendly_error() {
        let s = settings("openai", "gpt-4o-mini", "https://api.openai.com/v1", "");
        let result = stream_chat(&s, &[], |_| {}).await;
        assert!(result.is_error);
        assert!(
            result.content.contains("No API key set"),
            "got: {}",
            result.content
        );
    }

    #[tokio::test]
    async fn unknown_provider_is_a_friendly_error() {
        let s = settings("nonexistent", "x", "https://x/v1", "k");
        let result = stream_chat(&s, &[], |_| {}).await;
        assert!(result.is_error);
        assert!(
            result.content.contains("Unknown provider"),
            "got: {}",
            result.content
        );
    }

    #[tokio::test]
    async fn custom_provider_without_base_url_is_a_friendly_error() {
        let s = settings("custom", "my-model", "", "k");
        let result = stream_chat(&s, &[], |_| {}).await;
        assert!(result.is_error);
        assert!(
            result.content.contains("base URL"),
            "got: {}",
            result.content
        );
    }

    #[tokio::test]
    async fn local_provider_works_without_key() {
        // ollama: no auth header, still hits the endpoint.
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let frames = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"local llama reply\"}}]}\r\n\r\n",
            "data: [DONE]\r\n\r\n",
        );
        let base = fake_sse_server(frames, 8, capture.clone());
        let s = settings("ollama", "llama3.2", &base, "");
        let result = stream_chat(&s, &[], |_| {}).await;
        assert!(!result.is_error, "unexpected error: {}", result.content);
        let c = capture.lock().unwrap();
        assert!(
            !c.headers.to_lowercase().contains("authorization"),
            "got: {}",
            c.headers
        );
    }

    // ── streaming: stream_chat against fake SSE servers ──────────────────

    #[tokio::test]
    async fn stream_chat_openai_compat_assembles_deltas() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        // Two content frames + the [DONE] sentinel; split mid-first-frame to
        // prove partial SSE lines across TCP chunks still parse.
        let frames = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hi \"}}]}\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"there\"}}]}\r\n\r\n",
            "data: [DONE]\r\n\r\n",
        );
        let base = fake_sse_server(frames, 17, capture.clone());
        let s = settings("openai", "gpt-4o-mini", &base, "sk-test");
        let history = vec![("user".to_string(), "hello".to_string())];

        let deltas: std::sync::Arc<std::sync::Mutex<Vec<String>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let out = deltas.clone();
        let result = stream_chat(&s, &history, move |d| out.lock().unwrap().push(d)).await;
        assert!(!result.is_error, "unexpected error: {}", result.content);
        assert_eq!(
            *deltas.lock().unwrap(),
            vec!["Hi ".to_string(), "there".to_string()]
        );
        assert_eq!(result.content, "Hi there");

        let c = capture.lock().unwrap();
        let body: Value = serde_json::from_str(&c.body).unwrap();
        assert_eq!(body["stream"], true);
    }

    #[tokio::test]
    async fn stream_chat_gemini_hits_stream_endpoint() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let frames = concat!(
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Hi \"}]}}]}\r\n\r\n",
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"gemini\"}]}}]}\r\n\r\n",
        );
        let base = fake_sse_server(frames, 40, capture.clone());
        let s = settings("gemini", "gemini-2.5-flash", &base, "gtest");

        let deltas: std::sync::Arc<std::sync::Mutex<Vec<String>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let out = deltas.clone();
        let result = stream_chat(&s, &[], move |d| out.lock().unwrap().push(d)).await;
        assert!(!result.is_error, "unexpected error: {}", result.content);
        assert_eq!(result.content, "Hi gemini");

        let c = capture.lock().unwrap();
        assert!(
            c.request_line
                .contains(":streamGenerateContent?alt=sse&key=gtest"),
            "got: {}",
            c.request_line
        );
    }

    #[tokio::test]
    async fn stream_chat_anthropic_only_uses_text_deltas() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        // A realistic mix: message_start (no text), two content_block_delta
        // events, message_stop — only the deltas contribute reply text.
        let frames = concat!(
            "event: message_start\r\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"m1\"}}\r\n\r\n",
            "event: content_block_delta\r\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi \"}}\r\n\r\n",
            "event: content_block_delta\r\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"claude\"}}\r\n\r\n",
            "event: message_stop\r\ndata: {\"type\":\"message_stop\"}\r\n\r\n",
        );
        let base = fake_sse_server(frames, 55, capture.clone());
        let s = settings("anthropic", "claude-3-5-haiku-latest", &base, "sk-ant");

        let deltas: std::sync::Arc<std::sync::Mutex<Vec<String>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let out = deltas.clone();
        let result = stream_chat(&s, &[], move |d| out.lock().unwrap().push(d)).await;
        assert!(!result.is_error, "unexpected error: {}", result.content);
        assert_eq!(
            *deltas.lock().unwrap(),
            vec!["Hi ".to_string(), "claude".to_string()]
        );
        assert_eq!(result.content, "Hi claude");

        let c = capture.lock().unwrap();
        let body: Value = serde_json::from_str(&c.body).unwrap();
        assert_eq!(body["stream"], true);
    }

    #[tokio::test]
    async fn stream_chat_reports_http_errors() {
        // Same 401 listener pattern as `http_error_status_is_reported`.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for mut stream in listener.incoming().filter_map(Result::ok) {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                let mut content_length = 0usize;
                loop {
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(rest) = line.to_lowercase().strip_prefix("content-length:") {
                        content_length = rest.trim().parse().unwrap_or(0);
                    }
                    line.clear();
                }
                let mut body = vec![0u8; content_length];
                let _ = reader.read_exact(&mut body);
                let reply = r#"{"error":{"message":"bad key"}}"#;
                let response = format!(
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.len(),
                    reply
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        let s = settings(
            "openai",
            "gpt-4o-mini",
            &format!("http://{addr}/v1"),
            "bad-key",
        );
        let result = stream_chat(&s, &[], |_| {}).await;
        assert!(result.is_error);
        assert!(result.content.contains("401"), "got: {}", result.content);
    }

    // ── model fetching: parsers ──────────────────────────────────────────

    #[test]
    fn parse_models_openai_compat_collects_ids() {
        let v = json!({ "data": [{ "id": "gpt-4o-mini" }, { "id": "gpt-4o" }] });
        assert_eq!(
            parse_models_openai_compat(&v).unwrap(),
            vec!["gpt-4o-mini", "gpt-4o"]
        );
    }

    #[test]
    fn parse_models_gemini_strips_prefix() {
        let v = json!({ "models": [{ "name": "models/gemini-2.5-flash" }, { "name": "models/gemini-2.5-pro" }] });
        assert_eq!(
            parse_models_gemini(&v).unwrap(),
            vec!["gemini-2.5-flash", "gemini-2.5-pro"]
        );
    }

    #[test]
    fn parse_models_anthropic_collects_ids() {
        let v = json!({ "data": [{ "id": "claude-3-5-haiku-latest", "type": "model" }] });
        assert_eq!(
            parse_models_anthropic(&v).unwrap(),
            vec!["claude-3-5-haiku-latest"]
        );
    }

    #[test]
    fn parse_models_empty_is_error() {
        assert!(parse_models_openai_compat(&json!({ "data": [] })).is_err());
        assert!(parse_models_openai_compat(&json!({ "foo": 1 })).is_err());
    }

    // ── model fetching: full pipeline against fake servers ───────────────

    #[tokio::test]
    async fn fetch_models_openai_compat() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let base = fake_server(
            r#"{"data":[{"id":"gpt-4o-mini"},{"id":"gpt-4o"}]}"#,
            capture.clone(),
        );
        let s = settings("openai", "gpt-4o-mini", &base, "sk-test");
        let models = fetch_models(&s).await.expect("fetch should succeed");
        assert_eq!(models, vec!["gpt-4o-mini", "gpt-4o"]);
        let c = capture.lock().unwrap();
        assert!(
            c.request_line.starts_with("GET /v1/models"),
            "got: {}",
            c.request_line
        );
        assert!(c
            .headers
            .to_lowercase()
            .contains("authorization: bearer sk-test"));
    }

    #[tokio::test]
    async fn fetch_models_gemini() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let base = fake_server(
            r#"{"models":[{"name":"models/gemini-2.5-flash"}]}"#,
            capture.clone(),
        );
        let s = settings("gemini", "gemini-2.5-flash", &base, "gtest");
        let models = fetch_models(&s).await.expect("fetch should succeed");
        assert_eq!(models, vec!["gemini-2.5-flash"]);
        let c = capture.lock().unwrap();
        assert!(
            c.request_line.starts_with("GET /v1/models?key=gtest"),
            "got: {}",
            c.request_line
        );
    }

    #[tokio::test]
    async fn fetch_models_anthropic() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let base = fake_server(
            r#"{"data":[{"id":"claude-3-5-haiku-latest"}]}"#,
            capture.clone(),
        );
        let s = settings("anthropic", "claude-3-5-haiku-latest", &base, "sk-ant");
        let models = fetch_models(&s).await.expect("fetch should succeed");
        assert_eq!(models, vec!["claude-3-5-haiku-latest"]);
        let c = capture.lock().unwrap();
        assert!(
            c.request_line.starts_with("GET /v1/models"),
            "got: {}",
            c.request_line
        );
        assert!(c.headers.to_lowercase().contains("x-api-key: sk-ant"));
    }

    #[tokio::test]
    async fn fetch_models_without_key_is_friendly_error() {
        let s = settings("openai", "gpt-4o-mini", "https://api.openai.com/v1", "");
        let err = fetch_models(&s).await.expect_err("fetch should fail");
        assert_eq!(err, AiError::NoApiKey);
    }

    /// Guard rules: preflight only on the real OpenRouter endpoint, never on a
    /// user-supplied base_url override (a proxy may not implement /auth/key).
    #[test]
    fn openrouter_key_check_guard_rules() {
        assert!(openrouter_needs_key_check("openrouter", "", "sk-or-v1-x"));
        assert!(!openrouter_needs_key_check("openai", "", "sk-x"));
        assert!(!openrouter_needs_key_check(
            "openrouter",
            "https://my-proxy/v1",
            "sk-or-v1-x"
        ));
        assert!(!openrouter_needs_key_check("openrouter", "", ""));
        assert!(openrouter_needs_key_check("openrouter", "  ", "sk-or-v1-x")); // whitespace = default
    }

    /// OpenRouter's /models is public, so a dead key must be caught by the
    /// authenticated /auth/key preflight instead of silently "succeeding".
    #[tokio::test]
    async fn verify_openrouter_key_rejects_dead_key() {
        // A fake server that always answers 401 "User not found" (the exact
        // body OpenRouter returns for an invalid/revoked key).
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for mut stream in listener.incoming().filter_map(Result::ok) {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                let mut content_length = 0usize;
                loop {
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(rest) = line.to_lowercase().strip_prefix("content-length:") {
                        content_length = rest.trim().parse().unwrap_or(0);
                    }
                    line.clear();
                }
                let mut body = vec![0u8; content_length];
                let _ = reader.read_exact(&mut body);
                let reply = r#"{"error":{"message":"User not found.","code":401}}"#;
                let response = format!(
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.len(),
                    reply
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        let base = format!("http://{addr}/v1");
        let err = verify_openrouter_key(&base, "sk-or-v1-dead")
            .await
            .expect_err("dead key must fail");
        assert!(
            matches!(&err, AiError::Http { status: 401, body } if body.contains("User not found")),
            "got: {err:?}"
        );
    }

    /// A *valid* OpenRouter key passes the /auth/key preflight.
    #[tokio::test]
    async fn verify_openrouter_key_accepts_valid_key() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let base = fake_server(
            r#"{"data":{"label":"main","usage":0,"limit":1000,"is_free_tier":true}}"#,
            capture.clone(),
        );
        verify_openrouter_key(&base, "sk-or-v1-alive")
            .await
            .expect("valid key should pass");
        let c = capture.lock().unwrap();
        assert!(
            c.request_line.starts_with("GET /v1/auth/key"),
            "got: {}",
            c.request_line
        );
        assert!(c
            .headers
            .to_lowercase()
            .contains("authorization: bearer sk-or-v1-alive"));
    }

    /// A custom base_url override (proxy/relay) skips the /auth/key preflight
    /// and just fetches the model list — the override endpoint is trusted.
    #[tokio::test]
    async fn openrouter_with_custom_base_url_skips_preflight() {
        let capture = std::sync::Arc::new(std::sync::Mutex::new(Captured::default()));
        let base = fake_server(r#"{"data":[{"id":"openai/gpt-4o-mini"}]}"#, capture.clone());
        let s = settings("openrouter", "openai/gpt-4o-mini", &base, "sk-or-v1-alive");
        let models = fetch_models(&s)
            .await
            .expect("override endpoint should fetch");
        assert_eq!(models, vec!["openai/gpt-4o-mini"]);
        let c = capture.lock().unwrap();
        assert!(
            c.request_line.starts_with("GET /v1/models"),
            "preflight must be skipped for override, got: {}",
            c.request_line
        );
    }

    #[tokio::test]
    async fn http_error_status_is_reported() {
        // A listener that drains the request, then always answers 401.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            for mut stream in listener.incoming().filter_map(Result::ok) {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                let mut content_length = 0usize;
                loop {
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(rest) = line.to_lowercase().strip_prefix("content-length:") {
                        content_length = rest.trim().parse().unwrap_or(0);
                    }
                    line.clear();
                }
                let mut body = vec![0u8; content_length];
                let _ = reader.read_exact(&mut body);
                let reply = r#"{"error":{"message":"bad key"}}"#;
                let response = format!(
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.len(),
                    reply
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        let s = settings(
            "openai",
            "gpt-4o-mini",
            &format!("http://{addr}/v1"),
            "bad-key",
        );
        let result = stream_chat(&s, &[], |_| {}).await;
        assert!(result.is_error);
        assert!(result.content.contains("401"), "got: {}", result.content);
    }
}
