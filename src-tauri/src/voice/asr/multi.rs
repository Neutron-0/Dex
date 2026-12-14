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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct MultiAsrEngine {
    vosk: Mutex<Arc<VoskEngine>>,
    /// Resolved at construction and re-probed lazily: a model downloaded
    /// AFTER startup (Local Models tab) must become usable without a
    /// restart (the old resolve-once flag stayed false forever).
    offline_ready: AtomicBool,
    /// Shared cancellation flag handed to each per-call cloud engine, so
    /// MultiAsrEngine::cancel reaches the in-flight cloud request path.
    cloud_cancel: Arc<AtomicBool>,
}

impl MultiAsrEngine {
    pub fn new(model_dir: PathBuf) -> Self {
        let resolved = Self::find_vosk_model_path().unwrap_or(model_dir);
        let offline_ready = resolved.exists() && resolved.join("am").exists();
        let vosk = Arc::new(VoskEngine::new(resolved));
        Self {
            vosk: Mutex::new(vosk),
            offline_ready: AtomicBool::new(offline_ready),
            cloud_cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    fn vosk_engine(&self) -> Arc<VoskEngine> {
        self.vosk.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Re-probe for a Vosk model downloaded after startup; swap the engine
    /// when the resolved path changed.
    fn reload_if_needed(&self) {
        if self.offline_ready.load(Ordering::Relaxed) {
            return;
        }
        if let Some(path) = Self::find_vosk_model_path() {
            let mut guard = self.vosk.lock().unwrap_or_else(|e| e.into_inner());
            if guard.model_path() != &path {
                *guard = Arc::new(VoskEngine::new(path));
            }
            drop(guard);
            self.offline_ready.store(true, Ordering::SeqCst);
        }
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
        self.offline_ready.load(Ordering::Relaxed)
    }
}

impl AsrEngine for MultiAsrEngine {
    fn name(&self) -> &'static str {
        // Honest label: engine selection is per-utterance (cloud first,
        // Vosk fallback), so reporting the construction-time guess here
        // mislabeled every transcript event.
        "multi_asr"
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
        self.reload_if_needed();
        if self.is_offline_ready() {
            self.vosk_engine().warmup()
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
        self.vosk_engine().cancel();
        self.cloud_cancel.store(true, Ordering::SeqCst);
    }

    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String> {
        self.cloud_cancel.store(false, Ordering::SeqCst);
        self.reload_if_needed();
        let settings = load_settings();
        let active_provider = settings.provider.to_lowercase();
        let top_key = settings.api_key.trim().to_string();

        // 1. Check for Groq API Key. The top-level key is the active Settings
        // field and wins when the ACTIVE provider is Groq (or an xAI/Grok
        // provider holding a `gsk_…` key, which the rest of the app routes
        // to Groq as well).
        //
        // Key-prefix sniffing alone is unsafe: a custom/local provider that
        // proxies to Groq (or any other endpoint) holds the user's own key,
        // and sending it to api.groq.com would leak it to a provider the
        // user never selected. The per-provider snapshot is looked up by
        // provider id, so it stays trustworthy.
        let groq_key = {
            let from_top = if !top_key.is_empty()
                && (active_provider == "groq"
                    || ((active_provider == "grok" || active_provider == "xai")
                        && top_key.starts_with("gsk_")))
            {
                Some(top_key.clone())
            } else {
                None
            };
            from_top
                .or_else(|| {
                    settings
                        .providers
                        .get("groq")
                        .map(|p| p.api_key.trim().to_string())
                        .filter(|k| !k.is_empty())
                })
                .or_else(|| std::env::var("GROQ_API_KEY").ok().filter(|k| !k.trim().is_empty()))
        };

        // 2. Check for OpenAI API Key (whisper-1). Only the active OpenAI
        // provider's own key may be used here: an `sk-…` key that belongs to
        // another provider (OpenRouter, DeepSeek, a custom proxy, …) must
        // never be forwarded to api.openai.com.
        let openai_key = settings
            .providers
            .get("openai")
            .map(|p| p.api_key.trim().to_string())
            .filter(|k| !k.is_empty())
            .or_else(|| {
                if active_provider == "openai" {
                    let k = top_key.clone();
                    if !k.is_empty() { Some(k) } else { None }
                } else {
                    None
                }
            })
            .or_else(|| std::env::var("OPENAI_API_KEY").ok().filter(|k| !k.trim().is_empty()));

        let mut cloud_opts = options.clone();
        if cloud_opts.initial_prompt.is_none() {
            cloud_opts.initial_prompt = Some("Dex ambient AI desktop assistant. Dictation, code, programming, commands, Windows.".to_string());
        }

        // Enforce PrivacyGate before dispatching audio to cloud ASR
        let policy = crate::privacy::PrivacyGate::shared().get_policy();
        let cloud_asr_permitted = !policy.local_only_mode && policy.allow_cloud_egress;

        // Priority 1: High-accuracy Cloud Whisper if permitted by privacy policy & key exists.
        // Uses the exact model assigned to the speech-recognition role for the
        // provider (discovered live from the provider catalogue in Settings).
        // Cloud failures are logged + retained for the final error instead
        // of being silently masked by the next fallback tier.
        let mut first_cloud_error: Option<String> = None;
        if cloud_asr_permitted {
            if let Some(key) = groq_key {
                let groq_cfg = settings.providers.get("groq");
                let groq_model = groq_cfg
                    .map(|c| c.transcription_model.trim().to_string())
                    .filter(|m| !m.is_empty())
                    .or_else(|| {
                        if settings.provider.to_lowercase() == "groq" {
                            let m = settings.transcription_model.trim().to_string();
                            if !m.is_empty() { Some(m) } else { None }
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "whisper-large-v3-turbo".to_string());
                let groq_base = groq_cfg
                    .map(|c| c.base_url.clone())
                    .filter(|b| !b.trim().is_empty())
                    .unwrap_or_else(|| "https://api.groq.com/openai/v1".to_string());
                let engine = CloudWhisperEngine::for_groq_with_model(key, groq_model, &groq_base)
                    .with_cancel_flag(Arc::clone(&self.cloud_cancel));
                match engine.transcribe(audio, &cloud_opts) {
                    Ok(t) if !t.text.trim().is_empty() => return Ok(t),
                    Ok(_) => {
                        log::debug!(target: "voice", "Groq Whisper returned empty transcript; falling through");
                    }
                    Err(e) => {
                        log::warn!(target: "voice", "Groq Whisper ASR failed, falling through: {e}");
                        if first_cloud_error.is_none() {
                            first_cloud_error = Some(format!("Groq: {e}"));
                        }
                    }
                }
            }

            if let Some(key) = openai_key {
                let openai_cfg = settings.providers.get("openai");
                let openai_model = openai_cfg
                    .map(|c| c.transcription_model.trim().to_string())
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "whisper-1".to_string());
                let openai_base = openai_cfg
                    .map(|c| c.base_url.clone())
                    .filter(|b| !b.trim().is_empty())
                    .unwrap_or_else(|| "https://api.openai.com/v1".to_string());
                let engine = CloudWhisperEngine::for_openai_with_model(key, openai_model, &openai_base)
                    .with_cancel_flag(Arc::clone(&self.cloud_cancel));
                match engine.transcribe(audio, &cloud_opts) {
                    Ok(t) if !t.text.trim().is_empty() => return Ok(t),
                    Ok(_) => {
                        log::debug!(target: "voice", "OpenAI Whisper returned empty transcript; falling through");
                    }
                    Err(e) => {
                        log::warn!(target: "voice", "OpenAI Whisper ASR failed, falling through: {e}");
                        if first_cloud_error.is_none() {
                            first_cloud_error = Some(format!("OpenAI: {e}"));
                        }
                    }
                }
            }
        }

        // Priority 2: Local offline Vosk Kaldi acoustic model (loaded lazily
        // on this first offline transcription, not at app startup).
        if self.is_offline_ready() {
            return self.vosk_engine().transcribe(audio, options);
        }

        let guidance = "Speech recognition: Enter a free Groq or OpenAI API key in Settings for high-accuracy Whisper transcription, or download Vosk in Local Models for offline speech recognition.";
        Err(match first_cloud_error {
            Some(e) => format!("{guidance} (cloud ASR also failed: {e})"),
            None => guidance.to_string(),
        })
    }
}
