//! Dictation & Voice Typing Subsystem — Halfvoice extraction + Wispr Flow AI formatting via Groq.

pub mod audio;
pub mod engine;
pub mod groq;
pub mod inject;

/// Lifecycle state of a dictation session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DictationState {
    /// Inactive, waiting for push-to-talk key press.
    Idle,
    /// Actively recording microphone input buffer.
    Listening,
    /// Running local speech-to-text inference.
    Transcribing,
    /// Routing raw transcript through Groq compound-mini for cleanup / agentic tool execution.
    Formatting,
    /// Injecting cleaned text or tool result into the active application.
    Injecting,
    /// Dictation completed successfully.
    Success(String),
    /// Error encountered during capture, transcription, formatting, or injection.
    Error(String),
}
