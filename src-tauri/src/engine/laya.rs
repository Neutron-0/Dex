//! Laya (System 1 Decision Engine) Client & Calibrated Inference Pipeline
//!
//! Implements support for Laya (`convaiinnovations/laya`), the non-autoregressive
//! ModernBERT-based decision model family. Unlike generative LLMs ("System 2"),
//! Laya evaluates state and typed questions in a single forward pass (~15-35ms)
//! returning mathematically calibrated probabilities without token-generation overhead.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

/// The three native question primitives supported by Laya
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum LayaQuestion {
    /// Categorical classification: selects one label from candidate options
    #[serde(rename = "choice")]
    Choice {
        instructions: String,
        options: Vec<String>,
        #[serde(default)]
        criteria: HashMap<String, String>,
    },
    /// Ordinal scale scoring (e.g. 1 to 5)
    #[serde(rename = "score")]
    Score {
        instructions: String,
        min: u32,
        max: u32,
        #[serde(default)]
        scale_description: Option<String>,
    },
    /// Calibrated binary probability decision (No / Yes / Unsure)
    #[serde(rename = "noul")]
    Noul {
        instructions: String,
    },
}

/// Output from a Laya prediction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayaPrediction {
    /// Resulting label for `choice` questions
    #[serde(default)]
    pub selected_choice: Option<String>,
    /// Calibrated confidence score (0.0 to 1.0)
    #[serde(default)]
    pub confidence: f32,
    /// Probability distribution over all candidate choices
    #[serde(default)]
    pub probabilities: HashMap<String, f32>,
    /// Expected numeric value for `score` questions
    #[serde(default)]
    pub expected_score: Option<f32>,
    /// Binary probability for `noul` questions
    #[serde(default)]
    pub is_yes: Option<bool>,
}

/// Request payload sent to Laya decision endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayaDecisionRequest {
    pub state: HashMap<String, String>,
    pub questions: HashMap<String, LayaQuestion>,
}

/// Response payload received from Laya decision endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayaDecisionResponse {
    pub predictions: HashMap<String, LayaPrediction>,
    pub latency_ms: Option<f64>,
}

/// Laya System 1 Decision Engine Client
#[derive(Debug, Clone)]
pub struct LayaEngine {
    pub endpoint: String,
    pub enabled: bool,
    pub confidence_threshold: f32,
    client: reqwest::Client,
}

/// Shared unreachable-server cooldown across all LayaEngine instances
/// (commands construct a fresh engine per call, so per-instance state
/// would never survive between calls), keyed BY ENDPOINT: after an
/// endpoint switch in Settings the new server must not inherit the old
/// one's 30 s cooldown.
fn laya_cooldown_cell(
) -> &'static std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>> {
    static CELL: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
    > = std::sync::OnceLock::new();
    CELL.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn cooldown_until(endpoint: &str) -> Option<std::time::Instant> {
    laya_cooldown_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(endpoint)
        .copied()
}

fn set_cooldown(endpoint: &str, until: std::time::Instant) {
    laya_cooldown_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(endpoint.to_string(), until);
}

/// How the most recent decision was produced: 0=none yet, 1=live server,
/// 2=in-process fallback heuristics. Lets callers label results honestly.
static LAYA_LAST_OUTCOME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn last_outcome_source() -> &'static str {
    match LAYA_LAST_OUTCOME.load(std::sync::atomic::Ordering::Relaxed) {
        1 => "laya_server",
        2 => "laya_fallback_heuristics",
        _ => "laya_unknown",
    }
}

fn mark_fallback_outcome() {
    LAYA_LAST_OUTCOME.store(2, std::sync::atomic::Ordering::Relaxed);
}

impl Default for LayaEngine {
    fn default() -> Self {
        Self::new("http://127.0.0.1:8000/api/decide", true, 0.80)
    }
}

impl LayaEngine {
    pub fn new(endpoint: &str, enabled: bool, confidence_threshold: f32) -> Self {
        // Redirects disabled: the egress gate approves the configured
        // endpoint only — a 307 to a remote URL must not carry the
        // goal/transcript state off-loopback past that gate.
        // Fail loud on build failure instead of falling back to a default
        // client (no timeout, redirects followed) that silently loses the
        // 350 ms budget and the redirect-refusal the egress gate relies on.
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(350))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("Laya HTTP client must build (TLS backend unavailable?)");

        Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            enabled,
            confidence_threshold,
            client,
        }
    }

    /// Privacy egress check for outbound Laya requests: state values may
    /// carry the user's goal/transcript text. Loopback endpoints (the
    /// default) pass the gate; remote endpoints are blocked in local-only
    /// mode or when cloud egress is disabled.
    fn egress_allowed(
        &self,
        state: &HashMap<String, String>,
        questions: &HashMap<String, LayaQuestion>,
    ) -> bool {
        let mut sample = String::new();
        for value in state.values() {
            sample.push_str(value);
            sample.push('\n');
        }
        for question in questions.values() {
            match question {
                LayaQuestion::Choice { instructions, .. } => sample.push_str(instructions),
                LayaQuestion::Score { instructions, .. } => sample.push_str(instructions),
                LayaQuestion::Noul { instructions } => sample.push_str(instructions),
            }
        }
        crate::privacy::PrivacyGate::shared()
            .validate_egress(&sample, &self.endpoint)
            .is_ok()
    }

    /// Evaluates a batch of typed questions over a state dictionary.
    /// Falls back gracefully to calibrated in-process heuristics if the local endpoint is unreachable.
    pub async fn decide(
        &self,
        state: HashMap<String, String>,
        questions: HashMap<String, LayaQuestion>,
    ) -> HashMap<String, LayaPrediction> {
        self.decide_with_source(state, questions).await.0
    }

    /// Like [`Self::decide`], but also reports how this specific call was
    /// answered ("laya_server" | "laya_fallback_heuristics") instead of
    /// forcing callers to read a process-global outcome that concurrent
    /// calls overwrite.
    pub async fn decide_with_source(
        &self,
        state: HashMap<String, String>,
        questions: HashMap<String, LayaQuestion>,
    ) -> (HashMap<String, LayaPrediction>, &'static str) {
        if !self.enabled {
            mark_fallback_outcome();
            return (self.fallback_calibrate(&state, &questions), "laya_fallback_heuristics");
        }

        // Server unreachable recently: go straight to calibrated fallback
        // instead of paying the request timeout on every call.
        {
            if let Some(until) = cooldown_until(&self.endpoint) {
                if std::time::Instant::now() < until {
                    mark_fallback_outcome();
                    return (self.fallback_calibrate(&state, &questions), "laya_fallback_heuristics");
                }
            }
        }

        let request_body = LayaDecisionRequest {
            state: state.clone(),
            questions: questions.clone(),
        };

        // Privacy egress gate: state values carry user text (the goal /
        // transcript). In local-only mode a remote Laya endpoint must not
        // receive it — fall back to in-process heuristics instead. (The
        // default endpoint is loopback, which the gate allows.)
        if !self.egress_allowed(&state, &questions) {
            mark_fallback_outcome();
            return (self.fallback_calibrate(&state, &questions), "laya_fallback_heuristics");
        }

        // Try local Laya server endpoint
        match self
            .client
            .post(&self.endpoint)
            .json(&request_body)
            .send()
            .await
        {
            Ok(response) if response.status().is_success() => {
                let bytes = crate::native::web::read_bytes_capped(response, 512 * 1024).await;
                if let Ok(bytes) = bytes {
                    if let Ok(data) = serde_json::from_slice::<LayaDecisionResponse>(&bytes) {
                        LAYA_LAST_OUTCOME.store(1, std::sync::atomic::Ordering::Relaxed);
                        set_cooldown(&self.endpoint, std::time::Instant::now());
                        return (data.predictions, "laya_server");
                    }
                }
            }
            _ => {}
        }

        set_cooldown(
            &self.endpoint,
            std::time::Instant::now() + Duration::from_secs(30),
        );
        mark_fallback_outcome();

        // Calibrated zero-cost fallback
        (self.fallback_calibrate(&state, &questions), "laya_fallback_heuristics")
    }

    /// Directly probe the remote Laya HTTP endpoint without falling back to local heuristics.
    pub async fn ping(&self) -> Result<Option<f64>, String> {
        let mut state = HashMap::new();
        state.insert("text".to_string(), "ping test".to_string());

        let mut questions = HashMap::new();
        questions.insert(
            "is_alive".to_string(),
            LayaQuestion::Noul {
                instructions: "Is this engine online?".to_string(),
            },
        );

        let request_body = LayaDecisionRequest { state, questions };

        if !self.egress_allowed(&request_body.state, &request_body.questions) {
            return Err(format!(
                "Laya endpoint '{}' blocked by privacy policy (egress disabled or local-only mode)",
                self.endpoint
            ));
        }

        let resp = match self.client.post(&self.endpoint).json(&request_body).send().await {
            Ok(r) => r,
            Err(e) => {
                // Unreachable: start the same per-endpoint cooldown the
                // decide path uses, so subsequent calls don't each pay
                // the full timeout against a dead server.
                set_cooldown(
                    &self.endpoint,
                    std::time::Instant::now() + Duration::from_secs(30),
                );
                return Err(format!("Laya endpoint '{}' unreachable: {e}", self.endpoint));
            }
        };

        if !resp.status().is_success() {
            set_cooldown(
                &self.endpoint,
                std::time::Instant::now() + Duration::from_secs(30),
            );
            return Err(format!("Laya endpoint '{}' returned HTTP {}", self.endpoint, resp.status()));
        }

        let bytes = crate::native::web::read_bytes_capped(resp, 512 * 1024).await?;
        let data: LayaDecisionResponse = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Invalid Laya response JSON from '{}': {e}", self.endpoint))?;

        if data.predictions.contains_key("is_alive") {
            Ok(data.latency_ms)
        } else {
            Err(format!("Laya endpoint '{}' returned empty predictions", self.endpoint))
        }
    }

    /// High-speed intent classification for the 3-Tier Voice Router
    pub async fn classify_voice_intent(&self, transcript: &str) -> Option<(String, f32)> {
        self.classify_voice_intent_with_source(transcript)
            .await
            .map(|(intent, conf, _)| (intent, conf))
    }

    /// Like [`Self::classify_voice_intent`], plus the per-call source label.
    pub async fn classify_voice_intent_with_source(
        &self,
        transcript: &str,
    ) -> Option<(String, f32, &'static str)> {
        let mut state = HashMap::new();
        state.insert("transcript".to_string(), transcript.to_string());

        let mut questions = HashMap::new();
        let mut criteria = HashMap::new();
        criteria.insert("snap_window".to_string(), "resize, snap, reposition or split active window on screen".to_string());
        criteria.insert("system_stats".to_string(), "query cpu, ram, memory, temperature, system performance".to_string());
        criteria.insert("control_hardware".to_string(), "adjust volume, mute, media playback or brightness".to_string());
        criteria.insert("take_screenshot".to_string(), "capture screen or take a screenshot snapshot".to_string());
        criteria.insert("som_click".to_string(), "click a numbered UI element or badge on screen".to_string());
        criteria.insert("deep_research".to_string(), "investigate, search web, or research a topic in-depth".to_string());
        criteria.insert("complex_react_plan".to_string(), "multi-step reasoning, complex instructions, or conversational chat".to_string());

        questions.insert(
            "intent".to_string(),
            LayaQuestion::Choice {
                instructions: "Classify the user utterance into the exact single intent or complex task".to_string(),
                options: vec![
                    "snap_window".to_string(),
                    "system_stats".to_string(),
                    "control_hardware".to_string(),
                    "take_screenshot".to_string(),
                    "som_click".to_string(),
                    "deep_research".to_string(),
                    "complex_react_plan".to_string(),
                ],
                criteria,
            },
        );

        let (predictions, source) = self.decide_with_source(state, questions).await;
        if let Some(pred) = predictions.get("intent") {
            if let Some(choice) = &pred.selected_choice {
                if pred.confidence >= self.confidence_threshold {
                    return Some((choice.clone(), pred.confidence, source));
                }
            }
        }

        None
    }

    // NOTE: a previous `score_tool_risk` LLM scorer was removed — it had
    // zero callers (approval gating is deterministic: tool policy +
    // autonomy tiers) and its failure default of 0.0 (safe) made wiring it
    // as a gate dangerous. Risk decisions must stay deterministic.

    /// Calibrated task intensity evaluation for model routing
    pub async fn evaluate_task_intensity(&self, prompt: &str) -> (bool, f32) {
        let mut state = HashMap::new();
        state.insert("prompt".to_string(), prompt.to_string());

        let mut questions = HashMap::new();
        questions.insert(
            "is_heavy".to_string(),
            LayaQuestion::Noul {
                instructions: "Does this task require deep architectural reasoning, multi-file code refactoring, complex planning, or high-intensity logic?".to_string(),
            },
        );

        let predictions = self.decide(state, questions).await;
        if let Some(pred) = predictions.get("is_heavy") {
            let is_heavy = pred.is_yes.unwrap_or(false);
            return (is_heavy, pred.confidence);
        }

        (false, 0.5)
    }

    /// Calibrated in-process fallback evaluator (used when local Laya server is offline)
    fn fallback_calibrate(
        &self,
        state: &HashMap<String, String>,
        questions: &HashMap<String, LayaQuestion>,
    ) -> HashMap<String, LayaPrediction> {
        let mut results = HashMap::new();

        for (q_id, question) in questions {
            match question {
                LayaQuestion::Choice { options, .. } => {
                    let mut best_option = options.first().cloned().unwrap_or_default();
                    let mut confidence = 0.5f32;
                    let text = state.values().cloned().collect::<Vec<_>>().join(" ").to_lowercase();

                    if q_id == "intent" {
                        if text.contains("snap") || text.contains("side of screen") || text.contains("split screen") || text.contains("half") {
                            best_option = "snap_window".to_string();
                            confidence = 0.88;
                        } else if text.contains("screenshot") || text.contains("snip") || text.contains("capture screen") {
                            // Before system_stats: "photo" contains "hot",
                            // which used to steal screenshot utterances.
                            best_option = "take_screenshot".to_string();
                            confidence = 0.94;
                        } else if text.contains("cpu") || text.contains("ram") || text.contains("usage") || text.contains("hot") || text.contains("temperature") {
                            best_option = "system_stats".to_string();
                            confidence = 0.91;
                        } else if text.contains("volume") || text.contains("louder") || text.contains("quieter") || text.contains("mute") {
                            best_option = "control_hardware".to_string();
                            confidence = 0.92;
                        } else if text.contains("research") || text.contains("find out everything about") || text.contains("deep search") {
                            best_option = "deep_research".to_string();
                            confidence = 0.89;
                        } else {
                            best_option = "complex_react_plan".to_string();
                            confidence = 0.85;
                        }
                    }

                    let mut probs = HashMap::new();
                    probs.insert(best_option.clone(), confidence);

                    results.insert(
                        q_id.clone(),
                        LayaPrediction {
                            selected_choice: Some(best_option),
                            confidence,
                            probabilities: probs,
                            expected_score: None,
                            is_yes: None,
                        },
                    );
                }
                LayaQuestion::Score { min, max, .. } => {
                    let tool_name = state.get("tool_name").cloned().unwrap_or_default();
                    let tool_args = state.get("tool_args").cloned().unwrap_or_default().to_lowercase();

                    let score: f32 = if matches!(
                        tool_name.as_str(),
                        "execute_terminal_command"
                            | "terminal_create_session"
                            | "terminal_send_input"
                            | "execute_skill"
                    ) {
                        if tool_args.contains("rm ") || tool_args.contains("remove-item") || tool_args.contains("del ") || tool_args.contains("format ") {
                            5.0
                        } else {
                            3.5
                        }
                    } else if tool_name == "write_file" || tool_name == "code_edit" {
                        3.0
                    } else {
                        1.2
                    };

                    results.insert(
                        q_id.clone(),
                        LayaPrediction {
                            selected_choice: None,
                            confidence: 0.90,
                            probabilities: HashMap::new(),
                            expected_score: Some(score.clamp(*min as f32, *max as f32)),
                            is_yes: None,
                        },
                    );
                }
                LayaQuestion::Noul { .. } => {
                    let text = state.get("prompt").cloned().unwrap_or_default().to_lowercase();
                    let is_heavy = text.contains("refactor")
                        || text.contains("architect")
                        || text.contains("implement comprehensive")
                        || text.contains("engineer skill")
                        || text.len() > 300;

                    let conf = if is_heavy { 0.88 } else { 0.82 };

                    results.insert(
                        q_id.clone(),
                        LayaPrediction {
                            selected_choice: None,
                            confidence: conf,
                            probabilities: HashMap::new(),
                            expected_score: None,
                            is_yes: Some(is_heavy),
                        },
                    );
                }
            }
        }

        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn spawn_mock_laya() -> u16 {
        let body = "{\"predictions\":{\"intent\":{\"selected_choice\":\"snap_window\",\"confidence\":0.99,\"probabilities\":{\"snap_window\":0.99},\"expected_score\":null,\"is_yes\":null}},\"latency_ms\":12.0}";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        crate::utils::spawn_test_http_server(resp)
    }

    #[tokio::test]
    async fn server_predictions_are_used_when_endpoint_answers() {
        let port = spawn_mock_laya();
        let engine = LayaEngine::new(&format!("http://127.0.0.1:{port}/api/decide"), true, 0.80);
        // Fallback heuristics would say system_stats for this text; the mock
        // server says snap_window — proving the live endpoint path is used.
        let got = engine.classify_voice_intent("what is my cpu usage").await;
        assert_eq!(got, Some(("snap_window".to_string(), 0.99)));
    }

    #[tokio::test]
    async fn unreachable_server_falls_back_fast_after_first_probe() {
        // Bind then drop to obtain a closed (refused) port.
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let engine = LayaEngine::new(&format!("http://127.0.0.1:{port}/api/decide"), true, 0.80);
        let first = engine.classify_voice_intent("what is my cpu usage").await;
        assert_eq!(first, Some(("system_stats".to_string(), 0.91)));
        let start = std::time::Instant::now();
        let second = engine.classify_voice_intent("what is my cpu usage").await;
        assert_eq!(second, first);
        assert!(
            start.elapsed() < Duration::from_millis(200),
            "cooldown fallback must be instant, took {:?}",
            start.elapsed()
        );
    }
}
