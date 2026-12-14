//! Cloud Whisper ASR Engine
//!
//! Provides ultra-fast speech-to-text via Groq Whisper (`whisper-large-v3-turbo`, ~150ms)
//! or OpenAI Whisper (`whisper-1`).
//! Zero external audio encoding dependencies — writes raw 16kHz mono WAV in memory.

use super::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use reqwest::blocking::multipart::{Form, Part};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct CloudWhisperEngine {
    api_key: String,
    endpoint: String,
    model: String,
    cancel_flag: Arc<AtomicBool>,
}

impl CloudWhisperEngine {
    /// Share an external cancellation flag (multi-engine cancel must reach
    /// the per-call cloud engine instance).
    pub fn with_cancel_flag(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancel_flag = flag;
        self
    }

    pub fn new(api_key: String, endpoint: String, model: String) -> Self {
        Self {
            api_key,
            endpoint,
            model,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn for_groq(api_key: String) -> Self {
        Self::new(
            api_key,
            "https://api.groq.com/openai/v1/audio/transcriptions".to_string(),
            "whisper-large-v3-turbo".to_string(),
        )
    }

    /// Groq transcription with the exact model the user assigned to the
    /// speech-recognition role (discovered from the provider catalogue).
    pub fn for_groq_with_model(api_key: String, model: String, base_url: &str) -> Self {
        let base = base_url.trim().trim_end_matches('/');
        let endpoint = if base.is_empty() {
            "https://api.groq.com/openai/v1/audio/transcriptions".to_string()
        } else {
            format!("{base}/audio/transcriptions")
        };
        Self::new(api_key, endpoint, model)
    }

    /// OpenAI transcription with the user-assigned speech-recognition model.
    pub fn for_openai_with_model(api_key: String, model: String, base_url: &str) -> Self {
        let base = base_url.trim().trim_end_matches('/');
        let endpoint = if base.is_empty() {
            "https://api.openai.com/v1/audio/transcriptions".to_string()
        } else {
            format!("{base}/audio/transcriptions")
        };
        Self::new(api_key, endpoint, model)
    }

    pub fn for_openai(api_key: String) -> Self {
        Self::new(
            api_key,
            "https://api.openai.com/v1/audio/transcriptions".to_string(),
            "whisper-1".to_string(),
        )
    }

    /// Encode 16kHz mono f32 samples to standard 16-bit PCM WAV bytes
    pub fn encode_wav(samples: &[f32]) -> Vec<u8> {
        let sample_rate: u32 = 16000;
        let channels: u16 = 1;
        let bits_per_sample: u16 = 16;
        let pcm_data_len = (samples.len() * 2) as u32;
        let file_len = 36 + pcm_data_len;

        let mut wav = Vec::with_capacity(44 + pcm_data_len as usize);

        // RIFF header
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&file_len.to_le_bytes());
        wav.extend_from_slice(b"WAVE");

        // Format chunk
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes()); // Chunk size
        wav.extend_from_slice(&1u16.to_le_bytes());  // Audio format (1 = PCM)
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        wav.extend_from_slice(&byte_rate.to_le_bytes());
        let block_align = channels * (bits_per_sample / 8);
        wav.extend_from_slice(&block_align.to_le_bytes());
        wav.extend_from_slice(&bits_per_sample.to_le_bytes());

        // Data chunk
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&pcm_data_len.to_le_bytes());

        // PCM 16-bit samples
        for &s in samples {
            let clamped = s.clamp(-1.0, 1.0);
            let sample_i16 = (clamped * 32767.0) as i16;
            wav.extend_from_slice(&sample_i16.to_le_bytes());
        }

        wav
    }
}

impl AsrEngine for CloudWhisperEngine {
    fn name(&self) -> &'static str {
        "cloud_whisper"
    }

    fn capabilities(&self) -> AsrCapabilities {
        AsrCapabilities {
            supports_streaming: false,
            supports_vocabulary_bias: true,
            supports_language_detection: true,
            supports_gpu: true,
            supports_cancellation: true,
        }
    }

    fn warmup(&self) -> Result<(), String> {
        if self.api_key.trim().is_empty() {
            Err("Cloud Whisper requires an API key".to_string())
        } else {
            Ok(())
        }
    }

    fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String> {
        let start = Instant::now();
        // NOTE: intentionally no reset of cancel_flag here — the multi
        // engine owns the shared flag lifecycle (reset at call start), so
        // a cancel issued just before dispatch is honored, not erased.
        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Transcription cancelled".to_string());
        }

        if self.api_key.trim().is_empty() {
            return Err("Missing API key for Cloud Whisper speech recognition".to_string());
        }

        // Defense in depth: the multi-engine selector already gates cloud
        // dispatch on policy, but enforce at the network boundary too so a
        // future direct caller cannot bypass local-only mode with audio.
        crate::privacy::PrivacyGate::shared()
            .validate_egress("", &self.endpoint)
            .map_err(|e| format!("Privacy policy blocked cloud ASR egress: {e}"))?;

        // Never send the API key + audio over plaintext HTTP to a remote
        // host. Loopback endpoints (local proxies/Ollama-style) are exempt.
        {
            let ep = self.endpoint.trim().to_ascii_lowercase();
            if let Some(rest) = ep.strip_prefix("http://") {
                let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
                let host = authority
                    .rsplit('@')
                    .next()
                    .unwrap_or(authority)
                    .trim_start_matches('[')
                    .split(']')
                    .next()
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or("");
                let is_loopback = host == "127.0.0.1"
                    || host == "localhost"
                    || host == "::1"
                    || host.ends_with(".local");
                if !is_loopback {
                    return Err(format!(
                        "Refusing plaintext HTTP cloud ASR endpoint '{host}': the API key and audio would be sent unencrypted. Use an https:// endpoint."
                    ));
                }
            }
        }

        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Transcription cancelled".to_string());
        }

        if audio.is_empty() {
            return Ok(Transcript {
                text: String::new(),
                confidence: Some(1.0),
                duration: Duration::from_millis(0),
                language: options.language.clone(),
            });
        }

        let wav_bytes = Self::encode_wav(audio);

        let part = Part::bytes(wav_bytes)
            .file_name("audio.wav")
            .mime_str("audio/wav")
            .map_err(|e| format!("Failed to create audio part: {e}"))?;

        let mut form = Form::new()
            .text("model", self.model.clone())
            .text("response_format", "json")
            .part("file", part);

        if let Some(ref lang) = options.language {
            form = form.text("language", lang.clone());
        }

        if let Some(ref prompt) = options.initial_prompt {
            form = form.text("prompt", prompt.clone());
        }

        // Synchronous / blocking call via runtime handle or reqwest blocking
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {e}"))?;

        let resp = client
            .post(&self.endpoint)
            .header("Authorization", format!("Bearer {}", self.api_key.trim()))
            .multipart(form)
            .send()
            .map_err(|e| format!("Cloud Whisper request failed: {e}"))?;

        // Bounded reads: `resp.text()`/`resp.json()` buffer unbounded
        // bodies from the remote endpoint into memory.
        fn read_capped(resp: reqwest::blocking::Response, cap: usize) -> Result<Vec<u8>, String> {
            use std::io::Read;
            let mut buf = Vec::new();
            resp.take((cap + 1) as u64)
                .read_to_end(&mut buf)
                .map_err(|e| format!("Failed to read response body: {e}"))?;
            if buf.len() > cap {
                return Err(format!("Response body exceeded {cap}-byte cap"));
            }
            Ok(buf)
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let err_bytes = read_capped(resp, 64 * 1024).unwrap_or_default();
            let err_text = String::from_utf8_lossy(&err_bytes).into_owned();
            let excerpt = crate::utils::truncate_str(err_text.trim(), 500);
            return Err(format!("Cloud Whisper returned HTTP {status}: {excerpt}"));
        }

        let body_bytes = read_capped(resp, 1024 * 1024)?;
        let body_json: Value = serde_json::from_slice(&body_bytes)
            .map_err(|e| format!("Failed to parse Whisper JSON: {e}"))?;

        let text = body_json["text"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();

        Ok(Transcript {
            text,
            confidence: Some(0.95),
            duration: start.elapsed(),
            language: options.language.clone(),
        })
    }
}
