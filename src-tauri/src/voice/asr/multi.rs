//! Multi-Tier Resilient ASR Engine
//!
//! Intelligently resolves between:
//! 1. Local Offline Vosk Kaldi model (if downloaded on disk in models/)
//! 2. Cloud Whisper via Groq (whisper-large-v3-turbo, ~150ms latency)
//! 3. Cloud Whisper via OpenAI (whisper-1)
//! 4. Descriptive guidance when neither is available

use super::cloud_whisper::CloudWhisperEngine;
use super::vosk::VoskEngine;
use super::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use crate::state::settings::load_settings;
use std::path::PathBuf;
use std::sync::Arc;

pub struct MultiAsrEngine {
    vosk: Arc<VoskEngine>,
    model_dir: PathBuf,
}

impl MultiAsrEngine {
    pub fn new(model_dir: PathBuf) -> Self {
        let vosk = Arc::new(VoskEngine::new(model_dir.clone()));
        Self { vosk, model_dir }
    }

    pub fn is_offline_ready(&self) -> bool {
        self.model_dir.exists() && self.model_dir.join("am").exists()
    }
}

impl AsrEngine for MultiAsrEngine {
    fn name(&self) -> &'static str {
        if self.is_offline_ready() {
            "vosk_offline"
        } else {
            "cloud_whisper"
        }
    }

    fn capabilities(&self) -> AsrCapabilities {
        AsrCapabilities {
            supports_streaming: self.is_offline_ready(),
            supports_vocabulary_bias: true,
            supports_language_detection: true,
            supports_gpu: true,
            supports_cancellation: true,
        }
    }

    fn warmup(&self) -> Result<(), String> {
        if self.is_offline_ready() {
            self.vosk.warmup()
        } else {
            let settings = load_settings();
            if !settings.api_key.trim().is_empty() {
                Ok(())
            } else {
                Err("No speech-to-text model configured. Download Vosk or enter an API key in Settings.".to_string())
            }
        }
    }

    fn cancel(&self) {
        self.vosk.cancel();
    }

    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String> {
        // Priority 1: Local offline Vosk if present
        if self.is_offline_ready() {
            return self.vosk.transcribe(audio, options);
        }

        // Priority 2: Cloud Whisper via user's API Key
        let settings = load_settings();
        let api_key = settings.api_key.trim();
        let provider = settings.provider.to_lowercase();

        if !api_key.is_empty() {
            let engine = if provider == "groq" {
                CloudWhisperEngine::for_groq(api_key.to_string())
            } else {
                // Default to OpenAI or Groq endpoint
                CloudWhisperEngine::for_openai(api_key.to_string())
            };

            match engine.transcribe(audio, options) {
                Ok(t) => return Ok(t),
                Err(e) => {
                    // If OpenAI fails or returns quota error and provider is Groq, try Groq
                    if provider == "groq" {
                        return Err(format!("Groq Whisper STT failed: {e}"));
                    } else {
                        return Err(format!("Cloud Whisper STT failed: {e}"));
                    }
                }
            }
        }

        // Neither offline model nor API key is configured
        Err(
            "Speech recognition requires an ASR engine: either download the offline Vosk model in Local Models or set an API key in Settings."
                .to_string(),
        )
    }
}
