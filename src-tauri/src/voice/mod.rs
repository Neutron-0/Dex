//! Voice Subsystem & Smart Dictation
//!
//! Provides system-wide speech-to-text dictation, smart formatting, personal dictionary, and voice controls.

pub mod asr;
pub mod capture;
pub mod commands;
pub mod dictionary;
pub mod events;
pub mod formatter;
pub mod injector;
pub mod metrics;
pub mod pipeline;
pub mod profile;
pub mod vad;

pub use asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
pub use commands::{CommandParseResult, CommandParser, SpokenCommand};
pub use dictionary::PersonalDictionary;
pub use events::{DictationMode, VoiceEvent, VoiceState};
pub use formatter::DictationFormatter;
pub use metrics::VoiceLatencyMetrics;
pub use pipeline::VoicePipeline;
pub use profile::{DevCaseMode, LanguageProfile};
pub use vad::SilenceDetector;
