//! Voice Foundation Module
//!
//! Provides system-wide speech-to-text dictation and voice assistant capabilities.

pub mod asr;
pub mod capture;
pub mod events;
pub mod injector;
pub mod metrics;
pub mod pipeline;
pub mod vad;

pub use asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
pub use events::{DictationMode, VoiceEvent, VoiceState};
pub use metrics::VoiceLatencyMetrics;
pub use pipeline::VoicePipeline;
pub use vad::SilenceDetector;
