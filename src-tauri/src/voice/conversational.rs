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
    active_task_id: std::sync::Mutex<Option<String>>,
    last_goal: std::sync::Mutex<Option<String>>,
}

impl ConversationalSessionManager {
    pub fn new(follow_up_timeout_secs: u64) -> Self {
        Self {
            state: std::sync::Mutex::new(ConversationalState::Idle),
            is_speaking: Arc::new(AtomicBool::new(false)),
            last_turn_time: std::sync::Mutex::new(Instant::now()),
            follow_up_timeout: Duration::from_secs(follow_up_timeout_secs),
            active_task_id: std::sync::Mutex::new(None),
            last_goal: std::sync::Mutex::new(None),
        }
    }

    pub fn bind_task_context(&self, task_id: Option<String>, goal: Option<String>) {
        *self.active_task_id.lock().unwrap_or_else(|e| e.into_inner()) = task_id;
        *self.last_goal.lock().unwrap_or_else(|e| e.into_inner()) = goal;
    }

    /// Barge-in interruption that stops speaking state and preserves active task context.
    pub fn interrupt_and_preserve_context(
        &self,
        new_instruction: Option<&str>,
    ) -> (bool, Option<String>, Option<String>) {
        let was_speaking = self.handle_user_speech_start();
        let task_id = self.active_task_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let prev_goal = self.last_goal.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(instr) = new_instruction {
            *self.last_goal.lock().unwrap_or_else(|e| e.into_inner()) = Some(instr.to_string());
        }
        (was_speaking, task_id, prev_goal)
    }

    pub fn get_state(&self) -> ConversationalState {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_state(&self, new_state: ConversationalState) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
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
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *s = ConversationalState::ListeningForFollowUp;
        self.is_speaking.store(false, Ordering::SeqCst);
        *self.last_turn_time.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    /// Check if follow-up listening window has expired
    pub fn check_timeout(&self) -> bool {
        let s = self.get_state();
        if s == ConversationalState::ListeningForFollowUp {
            let last = *self.last_turn_time.lock().unwrap_or_else(|e| e.into_inner());
            if last.elapsed() > self.follow_up_timeout {
                self.set_state(ConversationalState::Idle);
                return true;
            }
        }
        false
    }
}
