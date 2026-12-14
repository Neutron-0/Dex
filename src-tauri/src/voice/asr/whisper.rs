//! Whisper Speech-to-Text Engine (whisper-rs / whisper.cpp)
//!
//! Implements `AsrEngine` using the Whisper C++ bindings.

use super::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(feature = "whisper")]
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub struct WhisperEngine {
    model_path: PathBuf,
    cancel_flag: Arc<AtomicBool>,
    /// Cached model context: constructing WhisperContext per utterance
    /// reloaded the full model every call. State is still created fresh
    /// per transcription from the shared context.
    #[cfg(feature = "whisper")]
    ctx_cache: std::sync::Mutex<Option<Arc<WhisperContext>>>,
}

impl WhisperEngine {
    pub fn new(model_path: PathBuf) -> Self {
        let engine = Self {
            model_path,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            #[cfg(feature = "whisper")]
            ctx_cache: std::sync::Mutex::new(None),
        };
        engine
    }

    #[cfg(feature = "whisper")]
    fn context(&self) -> Result<Arc<WhisperContext>, String> {
        {
            let guard = self.ctx_cache.lock().map_err(|e| e.to_string())?;
            if let Some(ctx) = guard.as_ref() {
                return Ok(Arc::clone(ctx));
            }
        }
        let ctx = WhisperContext::new_with_params(
            self.model_path.to_str().unwrap_or_default(),
            WhisperContextParameters::default(),
        )
        .map_err(|e| format!("Failed to create Whisper context: {e}"))?;
        let ctx = Arc::new(ctx);
        let mut guard = self.ctx_cache.lock().map_err(|e| e.to_string())?;
        if guard.is_none() {
            *guard = Some(Arc::clone(&ctx));
        }
        Ok(guard.as_ref().map(Arc::clone).unwrap_or(ctx))
    }
}

impl AsrEngine for WhisperEngine {
    fn name(&self) -> &'static str {
        "whisper"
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
        if !self.model_path.exists() {
            return Err(format!(
                "Whisper model file not found at {}",
                self.model_path.display()
            ));
        }
        // Honest warmup: actually load (and cache) the model context
        // instead of only checking the file exists.
        #[cfg(feature = "whisper")]
        {
            self.context()?;
        }
        Ok(())
    }

    fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    #[cfg(feature = "whisper")]
    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String> {
        let start = Instant::now();
        self.cancel_flag.store(false, Ordering::SeqCst);

        let ctx = self.context()?;

        let mut state = ctx
            .create_state()
            .map_err(|e| format!("Failed to create Whisper state: {e}"))?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        if let Some(ref lang) = options.language {
            params.set_language(Some(lang));
        }

        if let Some(ref prompt) = options.initial_prompt {
            params.set_initial_prompt(prompt);
        }

        state
            .full(params, audio)
            .map_err(|e| format!("Whisper inference failed: {e}"))?;

        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Transcription cancelled".to_string());
        }

        let num_segments = state
            .full_n_segments()
            .map_err(|e| format!("Failed to read segments: {e}"))?;
        let mut text = String::new();
        for i in 0..num_segments {
            if let Ok(segment) = state.full_get_segment_text(i) {
                text.push_str(&segment);
            }
        }

        Ok(Transcript {
            text: text.trim().to_string(),
            confidence: None,
            duration: start.elapsed(),
            language: options.language.clone(),
        })
    }

    #[cfg(not(feature = "whisper"))]
    fn transcribe(&self, _audio: &[f32], _options: &AsrOptions) -> Result<Transcript, String> {
        Err("Whisper engine feature is not enabled at build time".to_string())
    }
}
