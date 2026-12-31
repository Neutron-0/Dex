//! AsrEngine Abstraction & Capabilities Contract
//!
//! Defines the pluggable trait contract for offline speech-to-text (Vosk).

use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsrCapabilities {
    pub supports_streaming: bool,
    pub supports_vocabulary_bias: bool,
    pub supports_language_detection: bool,
    pub supports_gpu: bool,
    pub supports_cancellation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AsrOptions {
    pub language: Option<String>,
    pub initial_prompt: Option<String>,
    pub sample_rate: u32,
    pub translate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transcript {
    pub text: String,
    pub confidence: Option<f32>,
    pub duration: Duration,
    pub language: Option<String>,
}

pub trait AsrEngine: Send + Sync {
    /// Engine identifier (e.g. "vosk")
    fn name(&self) -> &'static str;

    /// Engine capability declarations
    fn capabilities(&self) -> AsrCapabilities;

    /// Transcribe 16 kHz mono f32 audio samples
    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String>;

    /// Transcribe with a restricted phrase grammar (for low-CPU wake-word / stop spotting).
    fn transcribe_grammar(&self, audio: &[f32], _phrases: &[&str]) -> Result<Transcript, String> {
        self.transcribe(audio, &AsrOptions::default())
    }

    /// Abort active decode if supported
    fn cancel(&self);

    /// Preload / warm up model in memory
    fn warmup(&self) -> Result<(), String>;
}

pub mod vosk;
pub mod parakeet;
pub mod catalog;
pub mod benchmark;

pub use vosk::VoskEngine;
pub use parakeet::{ParakeetEngine, ParakeetModelId, ParakeetModelStatus};
