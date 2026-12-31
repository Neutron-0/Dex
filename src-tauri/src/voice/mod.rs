//! Voice Subsystem & Smart Dictation
//!
//! Provides system-wide speech-to-text dictation, smart formatting, personal dictionary,
//! playback-gated echo suppression, always-on wake word detection, and conversational voice routing.

pub mod asr;
pub mod capture;
pub mod cleanup;
pub mod commands;
pub mod dictionary;
pub mod events;
pub mod formatter;
pub mod history;
pub mod injector;
pub mod metrics;
pub mod output_pipeline;
pub mod pipeline;
pub mod profile;
pub mod router;
pub mod tts;
pub mod vad;
pub mod wakeword;

pub use asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
pub use commands::{CommandParseResult, CommandParser, SpokenCommand};
pub use dictionary::PersonalDictionary;
pub use events::{DictationMode, VoiceEvent, VoiceSessionType, VoiceState};
pub use formatter::DictationFormatter;
pub use metrics::VoiceLatencyMetrics;
pub use pipeline::VoicePipeline;
pub use profile::{DevCaseMode, LanguageProfile};
pub use router::{DeterministicAction, RoutingDecision, VoiceRouter};
pub use tts::{NativeTtsEngine, NativeVoiceInfo, TtsStatus};
pub use vad::SilenceDetector;
pub use wakeword::{WakeWordConfig, WakeWordEngine, WakeWordResult};

