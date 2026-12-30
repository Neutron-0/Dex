//! Vosk Offline Speech-to-Text Engine
//!
//! Implements `AsrEngine` using the offline Vosk Kaldi acoustic model.

use super::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub struct VoskEngine {
    model_path: PathBuf,
    model: Mutex<Option<vosk::Model>>,
    cancel_flag: Arc<AtomicBool>,
}

impl VoskEngine {
    /// Construct without touching the acoustic model. The model (and its
    /// mmap/descriptor allocation) is loaded on first `warmup`/`transcribe`,
    /// so app startup and idle memory do not pay for offline ASR until the
    /// user actually speaks.
    pub fn new(model_path: PathBuf) -> Self {
        Self {
            model_path,
            model: Mutex::new(None),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn model_path(&self) -> &PathBuf {
        &self.model_path
    }

    pub fn is_available(&self) -> bool {
        self.model.lock().map(|m| m.is_some()).unwrap_or(false)
            || (self.model_path.exists() && self.model_path.join("am").exists())
    }

    /// Load the model on demand. Cheap no-op once loaded.
    fn ensure_loaded(&self) -> Result<(), String> {
        {
            let guard = self.model.lock().map_err(|e| e.to_string())?;
            if guard.is_some() {
                return Ok(());
            }
        }
        if !(self.model_path.exists() && self.model_path.join("am").exists()) {
            log::warn!(
                target: "voice",
                "Vosk model missing at {}",
                self.model_path.display()
            );
            return Err(format!(
                "Vosk model not found at {}. Run the Setup Wizard or check Voice & Dictation settings.",
                self.model_path.display()
            ));
        }
        let started = std::time::Instant::now();
        let loaded = vosk::Model::new(self.model_path.to_str().unwrap_or_default());
        let mut guard = self.model.lock().map_err(|e| e.to_string())?;
        if guard.is_none() {
            *guard = loaded;
        }
        if guard.is_some() {
            log::info!(
                target: "voice",
                "Vosk model loaded on demand from {} in {} ms",
                self.model_path.display(),
                started.elapsed().as_millis()
            );
            Ok(())
        } else {
            log::error!(
                target: "voice",
                "Vosk model failed to load from {}",
                self.model_path.display()
            );
            Err(format!(
                "Failed to load Vosk model from {}",
                self.model_path.display()
            ))
        }
    }

    pub fn reload_if_needed(&self, path: &std::path::Path) -> bool {
        let mut guard = match self.model.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        if guard.is_some() {
            return true;
        }
        if path.exists() && path.join("am").exists() {
            if let Some(m) = vosk::Model::new(path.to_str().unwrap_or_default()) {
                *guard = Some(m);
                return true;
            }
        }
        false
    }
}

impl AsrEngine for VoskEngine {
    fn name(&self) -> &'static str {
        "vosk"
    }

    fn capabilities(&self) -> AsrCapabilities {
        AsrCapabilities {
            supports_streaming: true,
            supports_vocabulary_bias: false,
            supports_language_detection: false,
            supports_gpu: false,
            supports_cancellation: true,
        }
    }

    fn warmup(&self) -> Result<(), String> {
        self.ensure_loaded()
    }

    fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    fn transcribe(
        &self,
        samples: &[f32],
        options: &AsrOptions,
    ) -> Result<Transcript, String> {
        let start = Instant::now();
        self.cancel_flag.store(false, Ordering::SeqCst);
        self.ensure_loaded()?;

        let guard = self.model.lock().map_err(|e| e.to_string())?;
        let model = guard
            .as_ref()
            .ok_or_else(|| format!("Vosk model not loaded from {}", self.model_path.display()))?;

        let mut recognizer = vosk::Recognizer::new(model, 16000.0)
            .ok_or_else(|| "Failed to create Vosk recognizer".to_string())?;

        let pcm_samples: Vec<i16> = samples
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();

        // Chunked decode (0.5 s slices) so cancel is observed DURING a
        // long utterance instead of only after the whole decode ran.
        const CHUNK: usize = 8000;
        for chunk in pcm_samples.chunks(CHUNK) {
            if self.cancel_flag.load(Ordering::SeqCst) {
                return Err("Transcription cancelled".to_string());
            }
            let _ = recognizer.accept_waveform(chunk);
        }
        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Transcription cancelled".to_string());
        }
        let result = recognizer.final_result();
        let text = result.single().map(|s| s.text).unwrap_or_default();

        Ok(Transcript {
            text: text.to_string(),
            // Honest metadata: Vosk gives no calibrated confidence here;
            // language comes from the caller's options, not a hardcoded "en".
            confidence: None,
            duration: start.elapsed(),
            language: options.language.clone(),
        })
    }

    fn transcribe_grammar(&self, samples: &[f32], phrases: &[&str]) -> Result<Transcript, String> {
        let start = Instant::now();
        self.cancel_flag.store(false, Ordering::SeqCst);
        self.ensure_loaded()?;

        let guard = self.model.lock().map_err(|e| e.to_string())?;
        let model = guard
            .as_ref()
            .ok_or_else(|| format!("Vosk model not loaded from {}", self.model_path.display()))?;

        let mut recognizer = vosk::Recognizer::new_with_grammar(model, 16000.0, phrases)
            .ok_or_else(|| "Failed to create Vosk grammar recognizer".to_string())?;

        let pcm_samples: Vec<i16> = samples
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();

        for chunk in pcm_samples.chunks(8000) {
            if self.cancel_flag.load(Ordering::SeqCst) {
                return Err("Transcription cancelled".to_string());
            }
            let _ = recognizer.accept_waveform(chunk);
        }
        let result = recognizer.final_result();
        let text = result.single().map(|s| s.text).unwrap_or_default();

        Ok(Transcript {
            text: text.to_string(),
            confidence: None,
            duration: start.elapsed(),
            language: None,
        })
    }
}
