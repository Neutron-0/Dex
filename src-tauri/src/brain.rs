//! Cloud AI engine via reqwest — OpenAI-compatible chat completions client.
//!
//! Simplified from the egui version: cloud-only, no async-trait,
//! uses Tauri events for streaming instead of mpsc channels.

use std::sync::Mutex;

use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Emitter};
use crate::config::Settings;

#[derive(serde::Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: MessageContent,
}

#[derive(Debug, Deserialize)]
struct MessageContent {
    #[serde(default)]
    content: String,
}

#[derive(serde::Serialize, Clone)]
struct ChatMessageBody {
    role: String,
    content: String,
}

/// A cloud brain that talks to any OpenAI-compatible API.
pub struct CloudApi {
    client: reqwest::Client,
    api_url: String,
    api_key: String,
    model: String,
    system_prompt: String,
    streaming: bool,
    history: Mutex<Vec<ChatMessageBody>>,
}

impl CloudApi {
    /// Build a cloud client from persisted settings.
    ///
    /// The Groq default base URL lacks the `/chat/completions` suffix, so we
    /// append it when missing.
    pub fn from_settings(s: &Settings) -> Self {
        let mut api_url = s.api_base_url.trim().to_string();
        if !api_url.ends_with("/chat/completions") {
            api_url = format!("{}/chat/completions", api_url.trim_end_matches('/'));
        }
        Self {
            client: reqwest::Client::new(),
            api_url,
            api_key: s.api_key.trim().to_string(),
            model: s.api_model_name.trim().to_string(),
            system_prompt: s.effective_system_prompt(),
            streaming: s
                .streaming_mode
                .allows(crate::config::EngineMode::CloudApi),
            history: Mutex::new(Vec::new()),
        }
    }

    /// Build the full message list for the API request.
    fn build_body(&self, prompt: &str, stream: bool) -> serde_json::Value {
        let mut messages: Vec<ChatMessageBody> = vec![ChatMessageBody {
            role: "system".into(),
            content: self.system_prompt.clone(),
        }];

        let history_snapshot = self
            .history
            .lock()
            .map(|h| h.clone())
            .unwrap_or_default();
        messages.extend(history_snapshot);

        messages.push(ChatMessageBody {
            role: "user".into(),
            content: prompt.to_string(),
        });

        json!({
            "model": self.model,
            "messages": messages,
            "temperature": 0.7,
            "max_tokens": 1024,
            "stream": stream,
        })
    }

    fn append(&self, role: &str, content: String) {
        if let Ok(mut h) = self.history.lock() {
            h.push(ChatMessageBody {
                role: role.to_string(),
                content,
            });
        }
    }

    /// Non-streaming chat completion.
    pub async fn chat(&self, prompt: &str) -> Result<String, String> {
        self.append("user", prompt.to_string());

        let body = self.build_body(prompt, false);
        let mut request = self.client.post(&self.api_url).json(&body);
        if !self.api_key.is_empty() {
            request = request.bearer_auth(&self.api_key);
        }

        let response = request.send().await.map_err(|e| {
            format!("Cloud request failed: {e}")
        })?;

        let status = response.status();
        let text = response.text().await.unwrap_or_default();

        let parsed: Result<ChatResponse, _> = serde_json::from_str(&text);
        let reply = match parsed {
            Ok(ChatResponse { choices }) => choices
                .into_iter()
                .next()
                .map(|c| c.message.content)
                .unwrap_or_else(|| format!("⚠️ Empty response (status {status})")),
            Err(e) => {
                if !status.is_success() {
                    format!("⚠️ Cloud API HTTP {status}: {text}")
                } else {
                    format!("⚠️ Could not parse response: {e}")
                }
            }
        };

        self.append("assistant", reply.clone());
        Ok(reply)
    }

    /// SSE streaming chat — emits `chat-token` events via Tauri AppHandle.
    pub async fn chat_stream(&self, prompt: &str, app: &AppHandle) -> Result<String, String> {
        if !self.streaming {
            return self.chat(prompt).await;
        }

        self.append("user", prompt.to_string());
        let body = self.build_body(prompt, true);

        let mut request = self.client.post(&self.api_url).json(&body);
        if !self.api_key.is_empty() {
            request = request.bearer_auth(&self.api_key);
        }

        let response = request.send().await.map_err(|e| {
            format!("Cloud streaming request failed: {e}")
        })?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(format!("⚠️ Cloud API HTTP {status}: {text}"));
        }

        let mut full = String::new();
        let mut stream = response.bytes_stream();
        let mut buf = String::new();

        while let Some(chunk) = stream.next().await {
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    let _ = app.emit(
                        "chat-error",
                        json!({ "message": format!("SSE read failed: {e}") }),
                    );
                    break;
                }
            };
            buf.push_str(&String::from_utf8_lossy(&chunk));

            while let Some(idx) = buf.find('\n') {
                let line = buf[..idx].trim().to_string();
                buf.drain(..=idx);

                if !line.starts_with("data:") {
                    continue;
                }
                let payload = line[5..].trim();
                if payload == "[DONE]" || payload.is_empty() {
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(payload) {
                    let delta = v
                        .pointer("/choices/0/delta/content")
                        .and_then(|c| c.as_str())
                        .unwrap_or("");
                    if delta.is_empty() {
                        continue;
                    }
                    full.push_str(delta);
                    let _ = app.emit("chat-token", json!({ "role": "speak", "text": delta }));
                }
            }
        }

        self.append("assistant", full.clone());
        Ok(full)
    }
}
