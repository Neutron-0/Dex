//! Voice Pipeline IPC Events
//!
//! Strongly-typed event payloads emitted over Tauri IPC to the Dictation HUD and stores.

use serde::{Deserialize, Serialize};
use super::metrics::VoiceLatencyMetrics;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DictationMode {
    PushToTalk,
    Toggle,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VoiceState {
    Idle,
    Listening,
    Transcribing,
    CancellationRequested,
    Stopping,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum VoiceEvent {
    /// Microphone capture has started
    RecordingStarted {
        session_id: String,
        mode: DictationMode,
    },
    /// Live audio volume level for visualizer (0.0 to 1.0)
    AudioLevel {
        session_id: String,
        db: f32,
        level: f32,
    },
    /// Partial transcription segment during decode
    PartialTranscript {
        session_id: String,
        partial: String,
    },
    /// Audio finalized and transcription complete
    TranscriptionReady {
        session_id: String,
        transcript: String,
        engine: String,
        duration_sec: f32,
    },
    /// Text has been injected into the active foreground window
    DictationInserted {
        session_id: String,
        inserted_text: String,
        method: String,
        metrics: VoiceLatencyMetrics,
    },
    /// Recording or transcription cancelled
    Cancelled {
        session_id: String,
        reason: String,
    },
    /// Error encountered in audio, ASR, or injection
    Error {
        session_id: Option<String>,
        error: String,
    },
}
