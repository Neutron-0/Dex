//! Voice IPC Event Types & State Enums

use crate::voice::metrics::VoiceLatencyMetrics;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationMode {
    PushToTalk,
    Toggle,
    Continuous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VoiceSessionType {
    #[default]
    Dictation,
    Assistant,
    Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceState {
    Idle,
    Listening,
    Transcribing,
    Routing,
    CancellationRequested,
    Stopping,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum VoiceEvent {
    RecordingStarted {
        session_id: String,
        mode: DictationMode,
        session_type: VoiceSessionType,
    },
    AudioLevel {
        session_id: String,
        db: f32,
        level: f32,
    },
    PartialTranscript {
        session_id: String,
        partial: String,
    },
    TranscriptionReady {
        session_id: String,
        transcript: String,
        engine: String,
        duration_sec: f32,
    },
    DictationInserted {
        session_id: String,
        inserted_text: String,
        method: String,
        metrics: VoiceLatencyMetrics,
    },
    AssistantActionStarted {
        session_id: String,
        action_text: String,
        is_deterministic: bool,
    },
    AssistantActionCompleted {
        session_id: String,
        action_text: String,
        result_summary: String,
        duration_ms: u64,
    },
    Cancelled {
        session_id: String,
        reason: String,
    },
    WakeWordDetected {
        keyword: String,
    },
    Error {
        session_id: Option<String>,
        error: String,
    },
}
