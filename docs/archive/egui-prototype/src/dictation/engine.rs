//! Main Dictation Orchestrator connecting AudioRecorder, Speech-to-Text, Groq LLM, and TextInjector.

use std::sync::mpsc;
use crate::settings::AppSettings;
use super::audio::AudioRecorder;
use super::inject::{InjectionMode, TextInjector};
use super::DictationState;

pub struct DictationEngine {
    recorder: AudioRecorder,
    injector: TextInjector,
    current_state: DictationState,
    state_tx: mpsc::Sender<DictationState>,
    state_rx: mpsc::Receiver<DictationState>,
}

impl Default for DictationEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl DictationEngine {
    pub fn new() -> Self {
        let (state_tx, state_rx) = mpsc::channel();
        Self {
            recorder: AudioRecorder::new(),
            injector: TextInjector::new(InjectionMode::Paste, true),
            current_state: DictationState::Idle,
            state_tx,
            state_rx,
        }
    }

    /// Begin push-to-talk recording on key down.
    pub fn start_listening(&mut self) {
        self.current_state = DictationState::Listening;
        self.recorder.start();
    }

    /// Stop push-to-talk recording on key release and trigger async Wispr Flow pipeline.
    pub fn finish_listening(&mut self, settings: AppSettings) {
        let samples = self.recorder.stop();
        if samples.is_empty() {
            self.current_state = DictationState::Idle;
            return;
        }

        self.current_state = DictationState::Transcribing;
        let tx = self.state_tx.clone();

        tokio::spawn(async move {
            let _ = tx.send(DictationState::Transcribing);

            // 1. Offline Speech-to-Text
            let raw_text = match crate::voice::transcribe_samples_mono(&samples, &settings.voice_language) {
                Ok(text) => text,
                Err(e) => {
                    let _ = tx.send(DictationState::Error(format!("Transcription failed: {e}")));
                    return;
                }
            };

            if raw_text.trim().is_empty() {
                let _ = tx.send(DictationState::Idle);
                return;
            }

            // 2. Groq Wispr Flow LLM formatting & agentic command execution
            let _ = tx.send(DictationState::Formatting);
            let formatted = match crate::dictation::groq::format_dictation(&raw_text, &settings).await {
                Ok(text) => text,
                Err(e) => {
                    crate::log::log(&format!("Groq formatting error ({e}); using raw text"));
                    raw_text
                }
            };

            if formatted.trim().is_empty() {
                let _ = tx.send(DictationState::Idle);
                return;
            }

            // 3. OS Text Injection
            let _ = tx.send(DictationState::Injecting);
            let mut injector = TextInjector::new(InjectionMode::Paste, true);
            match injector.inject(&formatted) {
                Ok(()) => {
                    let _ = tx.send(DictationState::Success(formatted));
                }
                Err(e) => {
                    let _ = tx.send(DictationState::Error(format!("Injection failed: {e}")));
                }
            }
        });
    }

    /// Poll for asynchronous pipeline state updates.
    pub fn poll_state(&mut self) -> Option<DictationState> {
        let mut latest = None;
        while let Ok(state) = self.state_rx.try_recv() {
            self.current_state = state.clone();
            latest = Some(state);
        }
        latest
    }

    /// Current dictation lifecycle state.
    pub fn state(&self) -> &DictationState {
        &self.current_state
    }

    /// Check if push-to-talk recording is in progress.
    pub fn is_listening(&self) -> bool {
        self.recorder.is_recording()
    }
}
