//! AsrEngine Abstraction & Capabilities Contract
//!
//! Defines the pluggable trait contract for acoustic speech-to-text engines (Whisper, Vosk).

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
    /// Engine identifier (e.g. "whisper", "vosk")
    fn name(&self) -> &'static str;

    /// Engine capability declarations
    fn capabilities(&self) -> AsrCapabilities;

    /// Transcribe 16 kHz mono f32 audio samples
    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String>;

    /// Abort active decode if supported
    fn cancel(&self);

    /// Preload / warm up model in memory
    fn warmup(&self) -> Result<(), String>;
}

pub mod vosk;
pub mod benchmark;
pub mod cloud_whisper;
pub mod multi;

pub use multi::MultiAsrEngine;
#[cfg(feature = "whisper")]
pub mod whisper;
