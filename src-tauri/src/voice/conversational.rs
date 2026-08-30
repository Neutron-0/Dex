//! Conversational Session & Barge-In Interruption Manager
//!
//! Orchestrates zero-touch conversational turns:
//! - Wake word trigger -> User query -> Execution -> Neural TTS Response -> Follow-up window.
//! - Instant Barge-In detection muting active TTS output when user interrupts.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationalState {
    Idle,
    ListeningForWakeWord,
    ActiveListening,
    ProcessingIntent,
    SpeakingResponse,
    ListeningForFollowUp,
}

pub struct ConversationalSessionManager {
    state: std::sync::Mutex<ConversationalState>,
    is_speaking: Arc<AtomicBool>,
    last_turn_time: std::sync::Mutex<Instant>,
    follow_up_timeout: Duration,
}

impl ConversationalSessionManager {
    pub fn new(follow_up_timeout_secs: u64) -> Self {
        Self {
            state: std::sync::Mutex::new(ConversationalState::Idle),
            is_speaking: Arc::new(AtomicBool::new(false)),
            last_turn_time: std::sync::Mutex::new(Instant::now()),
            follow_up_timeout: Duration::from_secs(follow_up_timeout_secs),
        }
    }

    pub fn get_state(&self) -> ConversationalState {
        *self.state.lock().unwrap()
    }

    pub fn set_state(&self, new_state: ConversationalState) {
        let mut s = self.state.lock().unwrap();
        *s = new_state;
        if new_state == ConversationalState::SpeakingResponse {
            self.is_speaking.store(true, Ordering::SeqCst);
        } else {
            self.is_speaking.store(false, Ordering::SeqCst);
        }
    }

    /// Check if user speaking causes a barge-in interruption
    pub fn handle_user_speech_start(&self) -> bool {
        let was_speaking = self.is_speaking.swap(false, Ordering::SeqCst);
        if was_speaking {
            self.set_state(ConversationalState::ActiveListening);
            true // Interrupted active response
        } else {
            let current = self.get_state();
            if current == ConversationalState::ListeningForFollowUp || current == ConversationalState::ListeningForWakeWord {
                self.set_state(ConversationalState::ActiveListening);
            }
            false
        }
    }

    pub fn complete_response(&self) {
        let mut s = self.state.lock().unwrap();
        *s = ConversationalState::ListeningForFollowUp;
        self.is_speaking.store(false, Ordering::SeqCst);
        *self.last_turn_time.lock().unwrap() = Instant::now();
    }

    /// Check if follow-up listening window has expired
    pub fn check_timeout(&self) -> bool {
        let s = self.get_state();
        if s == ConversationalState::ListeningForFollowUp {
            let last = *self.last_turn_time.lock().unwrap();
            if last.elapsed() > self.follow_up_timeout {
                self.set_state(ConversationalState::Idle);
                return true;
            }
        }
        false
    }
}
