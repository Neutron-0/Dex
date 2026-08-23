//! Voice Pipeline Orchestrator & State Machine
//!
//! Owns the authoritative state of the current voice/dictation session.
//! Integrates AudioCaptureHandle, VAD, AsrEngine, CommandParser, DictationFormatter,
//! PersonalDictionary, and TextInjector with full cancellation support.

use crate::voice::asr::{AsrEngine, AsrOptions};
use crate::voice::capture::AudioCaptureHandle;
use crate::voice::commands::{CommandParser, SpokenCommand};
use crate::voice::dictionary::PersonalDictionary;
use crate::voice::events::{DictationMode, VoiceEvent, VoiceState};
use crate::voice::formatter::DictationFormatter;
use crate::voice::injector::{InjectionMode, TextInjector};
use crate::voice::metrics::VoiceLatencyMetrics;
use crate::voice::profile::LanguageProfile;
use crate::voice::vad::{trim_silence, SilenceDetector};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_BACK, VK_CONTROL,
    VK_Z,
};

pub struct VoicePipeline {
    recorder: Option<AudioCaptureHandle>,
    asr: Arc<dyn AsrEngine>,
    injector: TextInjector,
    pub dictionary: PersonalDictionary,
    pub profile: LanguageProfile,
    event_tx: broadcast::Sender<VoiceEvent>,
    current_state: Arc<std::sync::Mutex<VoiceState>>,
    current_session: Arc<std::sync::Mutex<Option<String>>>,
    current_mode: Arc<std::sync::Mutex<Option<DictationMode>>>,
    silence_detector: Option<SilenceDetector>,
    cancel_requested: Arc<AtomicBool>,
    vad_threshold_db: f32,
    hangover_ms: u32,
    last_injected_len: usize,
}

impl VoicePipeline {
    pub fn new(
        asr: Arc<dyn AsrEngine>,
        vad_threshold_db: f32,
        hangover_ms: u32,
    ) -> (Self, broadcast::Receiver<VoiceEvent>) {
        let (event_tx, rx) = broadcast::channel(128);
        let recorder = AudioCaptureHandle::new(None).ok();

        let pipeline = Self {
            recorder,
            asr,
            injector: TextInjector::new(InjectionMode::Paste),
            dictionary: PersonalDictionary::new(),
            profile: LanguageProfile::default(),
            event_tx,
            current_state: Arc::new(std::sync::Mutex::new(VoiceState::Idle)),
            current_session: Arc::new(std::sync::Mutex::new(None)),
            current_mode: Arc::new(std::sync::Mutex::new(None)),
            silence_detector: None,
            cancel_requested: Arc::new(AtomicBool::new(false)),
            vad_threshold_db,
            hangover_ms,
            last_injected_len: 0,
        };

        (pipeline, rx)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<VoiceEvent> {
        self.event_tx.subscribe()
    }

    pub fn get_state(&self) -> VoiceState {
        self.current_state.lock().unwrap().clone()
    }

    pub fn start_session(&mut self, mode: DictationMode) -> Result<String, String> {
        let mut state_guard = self.current_state.lock().unwrap();
        if *state_guard != VoiceState::Idle && *state_guard != VoiceState::Cancelled && *state_guard != VoiceState::Error {
            return Err("Voice session already in progress".to_string());
        }

        let session_id = uuid::Uuid::new_v4().to_string();
        self.cancel_requested.store(false, Ordering::SeqCst);

        if self.recorder.is_none() {
            self.recorder = AudioCaptureHandle::new(None).ok();
        }

        let recorder = self
            .recorder
            .as_mut()
            .ok_or_else(|| "No microphone or audio input device available".to_string())?;

        recorder.start()?;

        *state_guard = VoiceState::Listening;
        *self.current_session.lock().unwrap() = Some(session_id.clone());
        *self.current_mode.lock().unwrap() = Some(mode.clone());

        if mode == DictationMode::Toggle {
            self.silence_detector = Some(SilenceDetector::new(
                self.vad_threshold_db,
                self.hangover_ms,
            ));
        } else {
            self.silence_detector = None;
        }

        let _ = self.event_tx.send(VoiceEvent::RecordingStarted {
            session_id: session_id.clone(),
            mode,
        });

        Ok(session_id)
    }

    pub fn poll_toggle_silence(&mut self) -> bool {
        let state = self.get_state();
        if state != VoiceState::Listening {
            return false;
        }

        if let (Some(ref mut recorder), Some(ref mut detector)) =
            (&mut self.recorder, &mut self.silence_detector)
        {
            let chunk = recorder.drain_new();
            if !chunk.is_empty() {
                let (db, level) = recorder.get_live_level();
                if let Some(ref session_id) = *self.current_session.lock().unwrap() {
                    let _ = self.event_tx.send(VoiceEvent::AudioLevel {
                        session_id: session_id.clone(),
                        db,
                        level,
                    });
                }
                if detector.feed(&chunk) {
                    return true;
                }
            }
        }
        false
    }

    pub async fn stop_session(&mut self) -> Result<Option<String>, String> {
        let session_id = {
            let guard = self.current_session.lock().unwrap();
            guard.clone().ok_or_else(|| "No active session to stop".to_string())?
        };

        {
            let mut state_guard = self.current_state.lock().unwrap();
            if *state_guard != VoiceState::Listening {
                return Ok(None);
            }
            *state_guard = VoiceState::Transcribing;
        }

        let mut metrics = VoiceLatencyMetrics::default();
        let finalization_start = Instant::now();

        let raw_samples = match self.recorder.as_mut() {
            Some(rec) => rec.stop()?,
            None => return Err("Recorder unavailable".to_string()),
        };

        metrics.capture_finalization_ms = finalization_start.elapsed().as_millis() as u64;

        if self.cancel_requested.load(Ordering::SeqCst) {
            self.handle_cancelled(&session_id, "User requested cancellation");
            return Ok(None);
        }

        // 1. VAD silence trimming
        let vad_start = Instant::now();
        let trimmed_audio = trim_silence(&raw_samples, self.vad_threshold_db);
        metrics.vad_ms = vad_start.elapsed().as_millis() as u64;

        if trimmed_audio.is_empty() {
            self.reset_state();
            let _ = self.event_tx.send(VoiceEvent::Cancelled {
                session_id: session_id.clone(),
                reason: "Silence only (no speech detected)".to_string(),
            });
            return Ok(None);
        }

        let duration_sec = trimmed_audio.len() as f32 / 16000.0;

        // 2. ASR Decode
        let asr_start = Instant::now();
        let asr_engine = Arc::clone(&self.asr);
        let audio_vec = trimmed_audio.to_vec();
        let cancel_flag = Arc::clone(&self.cancel_requested);

        let transcript_result = tokio::task::spawn_blocking(move || {
            if cancel_flag.load(Ordering::SeqCst) {
                return Err("Cancelled before ASR decode".to_string());
            }
            let opts = AsrOptions::default();
            asr_engine.transcribe(&audio_vec, &opts)
        })
        .await
        .map_err(|e| format!("ASR worker task panicked: {e}"))?;

        metrics.asr_ms = asr_start.elapsed().as_millis() as u64;

        if self.cancel_requested.load(Ordering::SeqCst) {
            self.handle_cancelled(&session_id, "User requested cancellation during ASR");
            return Ok(None);
        }

        let transcript = match transcript_result {
            Ok(t) => t,
            Err(e) => {
                self.reset_state();
                let _ = self.event_tx.send(VoiceEvent::Error {
                    session_id: Some(session_id.clone()),
                    error: format!("ASR decoding failed: {e}"),
                });
                return Err(e);
            }
        };

        if transcript.text.is_empty() {
            self.reset_state();
            let _ = self.event_tx.send(VoiceEvent::Cancelled {
                session_id: session_id.clone(),
                reason: "No recognizable speech in utterance".to_string(),
            });
            return Ok(None);
        }

        // 3. Command Parsing (scratch that, undo, clear)
        let parse_result = CommandParser::parse(&transcript.text);

        match parse_result.command {
            SpokenCommand::ScratchThat => {
                self.perform_scratch_that();
                let _ = self.event_tx.send(VoiceEvent::DictationInserted {
                    session_id: session_id.clone(),
                    inserted_text: "[Scratched]".to_string(),
                    method: "backspace_action".to_string(),
                    metrics,
                });
                self.reset_state();
                return Ok(Some("[Scratched]".to_string()));
            }
            SpokenCommand::Undo => {
                self.perform_undo();
                self.reset_state();
                return Ok(Some("[Undo]".to_string()));
            }
            SpokenCommand::ClearAll => {
                self.perform_clear_all();
                self.reset_state();
                return Ok(Some("[ClearAll]".to_string()));
            }
            SpokenCommand::None => {}
        }

        // 4. Natural Speech Cleanup & Smart Formatting
        let format_start = Instant::now();
        let formatted_text = DictationFormatter::format(
            &parse_result.remaining_text,
            &self.profile,
            Some(&self.dictionary),
        );
        metrics.formatting_ms = format_start.elapsed().as_millis() as u64;

        let _ = self.event_tx.send(VoiceEvent::TranscriptionReady {
            session_id: session_id.clone(),
            transcript: formatted_text.clone(),
            engine: self.asr.name().to_string(),
            duration_sec,
        });

        // 5. Text Injection into active window
        let inject_start = Instant::now();
        self.injector
            .inject(&formatted_text)
            .map_err(|e| format!("Text injection failed: {e}"))?;
        metrics.injection_ms = inject_start.elapsed().as_millis() as u64;

        self.last_injected_len = formatted_text.chars().count();
        metrics.compute_total();

        let _ = self.event_tx.send(VoiceEvent::DictationInserted {
            session_id: session_id.clone(),
            inserted_text: formatted_text.clone(),
            method: "paste_with_restore".to_string(),
            metrics,
        });

        self.reset_state();
        Ok(Some(formatted_text))
    }

    pub fn cancel_session(&mut self) {
        let (session_id, current_state) = {
            let session_guard = self.current_session.lock().unwrap();
            let state_guard = self.current_state.lock().unwrap();
            (session_guard.clone(), state_guard.clone())
        };

        if current_state == VoiceState::Idle || current_state == VoiceState::Cancelled {
            return;
        }

        self.cancel_requested.store(true, Ordering::SeqCst);
        *self.current_state.lock().unwrap() = VoiceState::CancellationRequested;

        if let Some(ref mut rec) = self.recorder {
            let _ = rec.stop();
        }
        self.asr.cancel();

        if let Some(id) = session_id {
            self.handle_cancelled(&id, "Cancelled by user");
        } else {
            self.reset_state();
        }
    }

    fn perform_scratch_that(&mut self) {
        let count = if self.last_injected_len > 0 && self.last_injected_len < 200 {
            self.last_injected_len
        } else {
            1
        };

        unsafe {
            for _ in 0..count {
                let mut input = INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_BACK,
                            wScan: 0,
                            dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                };
                let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
                input.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
                let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
            }
        }
        self.last_injected_len = 0;
    }

    fn perform_undo(&self) {
        unsafe {
            let inputs = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_CONTROL,
                            wScan: 0,
                            dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_Z,
                            wScan: 0,
                            dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0),
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_Z,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_CONTROL,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn perform_clear_all(&self) {
        self.perform_undo();
    }

    fn handle_cancelled(&mut self, session_id: &str, reason: &str) {
        *self.current_state.lock().unwrap() = VoiceState::Cancelled;
        let _ = self.event_tx.send(VoiceEvent::Cancelled {
            session_id: session_id.to_string(),
            reason: reason.to_string(),
        });
        self.reset_state();
    }

    fn reset_state(&mut self) {
        *self.current_state.lock().unwrap() = VoiceState::Idle;
        *self.current_session.lock().unwrap() = None;
        *self.current_mode.lock().unwrap() = None;
        self.silence_detector = None;
        self.cancel_requested.store(false, Ordering::SeqCst);
    }
}
