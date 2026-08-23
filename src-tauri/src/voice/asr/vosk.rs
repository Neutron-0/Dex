//! Vosk Offline Speech-to-Text Engine
//!
//! Implements `AsrEngine` using the offline Vosk Kaldi acoustic model.

use super::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub struct VoskEngine {
    model_path: PathBuf,
    model: Option<vosk::Model>,
    cancel_flag: Arc<AtomicBool>,
}

impl VoskEngine {
    pub fn new(model_path: PathBuf) -> Self {
        let model = vosk::Model::new(model_path.to_str().unwrap_or_default());
        Self {
            model_path,
            model,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_available(&self) -> bool {
        self.model.is_some()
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
        if self.model.is_none() {
            Err(format!(
                "Vosk model not found at {}",
                self.model_path.display()
            ))
        } else {
            Ok(())
        }
    }

    fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    fn transcribe(&self, audio: &[f32], _options: &AsrOptions) -> Result<Transcript, String> {
        let start = Instant::now();
        self.cancel_flag.store(false, Ordering::SeqCst);

        let model = self
            .model
            .as_ref()
            .ok_or_else(|| format!("Vosk model not loaded at {}", self.model_path.display()))?;

        let mut recognizer = vosk::Recognizer::new(model, 16000.0)
            .ok_or_else(|| "Failed to create Vosk Recognizer".to_string())?;

        // Convert f32 audio [-1.0, 1.0] to i16 PCM samples
        let i16_samples: Vec<i16> = audio
            .iter()
            .map(|&s| {
                let clamped = s.max(-1.0).min(1.0);
                (clamped * 32767.0) as i16
            })
            .collect();

        // Feed audio in chunks to allow cancellation check
        for chunk in i16_samples.chunks(1600) {
            if self.cancel_flag.load(Ordering::SeqCst) {
                return Err("Transcription cancelled".to_string());
            }
            let _ = recognizer.accept_waveform(chunk);
        }

        let final_result = recognizer.final_result();
        let text = match final_result {
            vosk::CompleteResult::Single(single) => single.text.to_string(),
            vosk::CompleteResult::Multiple(multi) => multi
                .alternatives
                .first()
                .map(|a| a.text.to_string())
                .unwrap_or_default(),
        };

        Ok(Transcript {
            text: text.trim().to_string(),
            confidence: None,
            duration: start.elapsed(),
            language: Some("en".to_string()),
        })
    }
}
