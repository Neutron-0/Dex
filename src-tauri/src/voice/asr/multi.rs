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
        let resolved = Self::find_vosk_model_path().unwrap_or_else(|| model_dir.clone());
        let vosk = Arc::new(VoskEngine::new(resolved.clone()));
        Self { vosk, model_dir: resolved }
    }

    /// Recursively and robustly locate any installed Vosk acoustic model on disk
    pub fn find_vosk_model_path() -> Option<PathBuf> {
        let candidates = [
            PathBuf::from("models/vosk-model-small-en-us-0.15"),
            PathBuf::from("models/vosk-model-small-en-us-0.15/vosk-model-small-en-us-0.15"),
            PathBuf::from("src-tauri/models/vosk-model-small-en-us-0.15"),
            PathBuf::from("src-tauri/models/vosk-model-small-en-us-0.15/vosk-model-small-en-us-0.15"),
            PathBuf::from("../models/vosk-model-small-en-us-0.15"),
            PathBuf::from("../models/vosk-model-small-en-us-0.15/vosk-model-small-en-us-0.15"),
            PathBuf::from("models/vosk-model-en-us-0.22"),
            PathBuf::from("models/vosk-model-en-us-0.22/vosk-model-en-us-0.22"),
            PathBuf::from("src-tauri/models/vosk-model-en-us-0.22"),
            PathBuf::from("src-tauri/models/vosk-model-en-us-0.22/vosk-model-en-us-0.22"),
            PathBuf::from("../models/vosk-model-en-us-0.22"),
        ];

        for c in &candidates {
            if c.exists() && c.join("am").exists() {
                return Some(c.clone());
            }
        }

        // Also check in %APPDATA%/Dex/models
        if let Some(data) = dirs::data_dir() {
            let appdata_candidates = [
                data.join("Dex").join("models").join("vosk-model-small-en-us-0.15"),
                data.join("Dex").join("models").join("vosk-model-small-en-us-0.15").join("vosk-model-small-en-us-0.15"),
                data.join("Dex").join("models").join("vosk-model-en-us-0.22"),
            ];
            for c in &appdata_candidates {
                if c.exists() && c.join("am").exists() {
                    return Some(c.clone());
                }
            }
        }

        None
    }

    pub fn is_offline_ready(&self) -> bool {
        Self::find_vosk_model_path().is_some()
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
        if let Some(path) = Self::find_vosk_model_path() {
            self.vosk.reload_if_needed(&path);
            self.vosk.warmup()
        } else {
            let settings = load_settings();
            if !settings.api_key.trim().is_empty() {
                Ok(())
            } else {
                Err("No speech-to-text model configured. Download Vosk in Local Models or enter an API key in Settings.".to_string())
            }
        }
    }

    fn cancel(&self) {
        self.vosk.cancel();
    }

    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String> {
        // Priority 1: Local offline Vosk if present on disk
        if let Some(path) = Self::find_vosk_model_path() {
            self.vosk.reload_if_needed(&path);
            return self.vosk.transcribe(audio, options);
        }

        // Priority 2: Cloud Whisper via user's API Key
        let settings = load_settings();
        let api_key = settings.api_key.trim();
        let provider = settings.provider.to_lowercase();

        if !api_key.is_empty() {
            // Groq Whisper supports <150ms transcription
            if provider == "groq" || api_key.starts_with("gsk_") {
                let engine = CloudWhisperEngine::for_groq(api_key.to_string());
                return engine.transcribe(audio, options);
            }

            // OpenAI Whisper
            if provider == "openai" || api_key.starts_with("sk-") {
                let engine = CloudWhisperEngine::for_openai(api_key.to_string());
                return engine.transcribe(audio, options);
            }

            // Provider is Grok / Anthropic / Ollama without direct audio transcription endpoint
            return Err(
                "Speech recognition requires an acoustic model: please download 'Vosk Small English' in the Local Models tab (runs 100% offline), or provide a Groq API key for real-time Cloud Whisper."
                    .to_string(),
            );
        }

        // Neither offline model nor API key is configured
        Err(
            "Speech recognition requires an ASR model: download the offline Vosk model in the Local Models tab or add a Groq/OpenAI key in Settings."
                .to_string(),
        )
    }
}
