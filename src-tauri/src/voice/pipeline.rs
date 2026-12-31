//! Voice Pipeline Orchestrator & State Machine
//!
//! Owns the authoritative state of the current voice/dictation/assistant session.
//! Integrates AudioCaptureHandle, VAD, AsrEngine, CommandParser, DictationFormatter,
//! PersonalDictionary, VoiceRouter, and TextInjector with full cancellation support.

use crate::engine::ExecutionRuntime;
use crate::tools::{create_default_tool_registry, ToolRegistry};
use crate::voice::asr::{AsrEngine, AsrOptions, ParakeetEngine};
use crate::voice::capture::{AudioCaptureHandle, PreRollBuffer};
use crate::voice::cleanup::{polish_with_holo, AppWritingStyle, CleanupModelRunner};
use crate::voice::dictionary::PersonalDictionary;
use crate::voice::events::{DictationMode, VoiceEvent, VoiceSessionType, VoiceState};
use crate::voice::formatter::DictationFormatter;
use crate::voice::history::{now_ms, DictationHistory, DictationHistoryEntry};
use crate::voice::injector::{is_focused_password_field, InjectionMode, TextInjector};
use crate::voice::metrics::VoiceLatencyMetrics;
use crate::voice::profile::LanguageProfile;
use crate::voice::router::{DeterministicAction, RoutingDecision, VoiceRouter};
use crate::voice::vad::{trim_silence, SilenceDetector};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;

pub struct VoicePipeline {
    recorder: Option<AudioCaptureHandle>,
    wake_recorder: Option<AudioCaptureHandle>,
    asr: Arc<dyn AsrEngine>,
    pub parakeet: Arc<ParakeetEngine>,
    pub cleanup: CleanupModelRunner,
    pub history: DictationHistory,
    pre_roll: PreRollBuffer,
    pending_pre_roll: Vec<f32>,
    injector: TextInjector,
    pub dictionary: PersonalDictionary,
    pub profile: LanguageProfile,
    pub runtime: Option<Arc<ExecutionRuntime>>,
    tools: Arc<ToolRegistry>,
    event_tx: broadcast::Sender<VoiceEvent>,
    current_state: Arc<std::sync::Mutex<VoiceState>>,
    current_session: Arc<std::sync::Mutex<Option<String>>>,
    current_mode: Arc<std::sync::Mutex<Option<DictationMode>>>,
    current_type: Arc<std::sync::Mutex<VoiceSessionType>>,
    silence_detector: Option<SilenceDetector>,
    cancel_requested: Arc<AtomicBool>,
    /// Foreground HWND captured at session start: dictation injection is
    /// refused if focus moved to another window during ASR (alt-tab would
    /// otherwise paste the text into the wrong application).
    inject_bound_hwnd: Arc<std::sync::Mutex<Option<isize>>>,
    inject_bound_app: Arc<std::sync::Mutex<Option<String>>>,
    command_selection: Arc<std::sync::Mutex<Option<String>>>,
    vad_threshold_db: f32,
    hangover_ms: u32,
    last_injected_len: usize,
    assistant_wait_timeout: std::time::Duration,
    pub wake_word: Arc<crate::voice::wakeword::WakeWordEngine>,
}

impl VoicePipeline {
    pub fn new(
        asr: Arc<dyn AsrEngine>,
        vad_threshold_db: f32,
        hangover_ms: u32,
    ) -> (Self, broadcast::Receiver<VoiceEvent>) {
        let (event_tx, rx) = broadcast::channel(128);
        // Lazy recorder: don't probe/open the audio device (worker thread +
        // WASAPI init) until the first session actually starts. Eager init
        // crashed headless CI runners with no audio endpoint and slowed
        // app startup for users who never dictate.
        let recorder = None;

        let pipeline = Self {
            recorder,
            wake_recorder: None,
            asr,
            parakeet: Arc::new(ParakeetEngine::default()),
            cleanup: CleanupModelRunner::new(),
            history: DictationHistory::new(),
            pre_roll: PreRollBuffer::default(),
            pending_pre_roll: Vec::new(),
            injector: TextInjector::new(InjectionMode::Paste),
            dictionary: PersonalDictionary::new(),
            profile: LanguageProfile::default(),
            runtime: None,
            tools: Arc::new(create_default_tool_registry()),
            event_tx,
            current_state: Arc::new(std::sync::Mutex::new(VoiceState::Idle)),
            current_session: Arc::new(std::sync::Mutex::new(None)),
            current_mode: Arc::new(std::sync::Mutex::new(None)),
            current_type: Arc::new(std::sync::Mutex::new(VoiceSessionType::Dictation)),
            silence_detector: None,
            cancel_requested: Arc::new(AtomicBool::new(false)),
            inject_bound_hwnd: Arc::new(std::sync::Mutex::new(None)),
            inject_bound_app: Arc::new(std::sync::Mutex::new(None)),
            command_selection: Arc::new(std::sync::Mutex::new(None)),
            vad_threshold_db,
            hangover_ms,
            last_injected_len: 0,
            assistant_wait_timeout: std::time::Duration::from_secs(12),
            wake_word: Arc::new(crate::voice::wakeword::WakeWordEngine::new(
                crate::voice::wakeword::WakeWordConfig::default(),
            )),
        };

        (pipeline, rx)
    }

    pub fn set_runtime(&mut self, runtime: Arc<ExecutionRuntime>) {
        self.tools = runtime.get_tool_registry();
        self.runtime = Some(runtime);
    }

    pub fn set_assistant_wait_timeout(&mut self, timeout: std::time::Duration) {
        self.assistant_wait_timeout = timeout;
    }

    pub fn toggle_wake_word_mute(&self) -> bool {
        self.wake_word.toggle_mute()
    }

    pub fn set_wake_word_muted(&self, muted: bool) {
        self.wake_word.set_muted(muted);
    }

    pub fn is_wake_word_muted(&self) -> bool {
        self.wake_word.is_muted()
    }

    pub fn process_wake_chunk(&self, samples: &[f32]) -> crate::voice::wakeword::WakeWordResult {
        let has_pending_approval = !crate::approval::ApprovalService::shared()
            .list_pending()
            .is_empty();
        self.process_wake_chunk_with_approvals(samples, has_pending_approval)
    }

    pub fn process_wake_chunk_with_approvals(
        &self,
        samples: &[f32],
        has_pending_approval: bool,
    ) -> crate::voice::wakeword::WakeWordResult {
        let res = self.wake_word.process_audio_with_asr_and_approvals(
            samples,
            self.asr.as_ref(),
            has_pending_approval,
        );
        if res.detected {
            if let Some(ref kw) = res.keyword {
                if let Some(transcript) = kw.strip_prefix("approval:") {
                    match crate::approval::ApprovalService::shared()
                        .resolve_voice_transcript(transcript)
                    {
                        Ok(Some(dec)) => {
                            let msg = if dec.approved {
                                "Approved."
                            } else {
                                "Rejected."
                            };
                            let _ = self.event_tx.send(VoiceEvent::AssistantActionCompleted {
                                session_id: "voice-approval".to_string(),
                                action_text: "Voice approval".to_string(),
                                result_summary: msg.to_string(),
                                duration_ms: 0,
                            });
                        }
                        Err(high_risk_err) => {
                            let _ = self.event_tx.send(VoiceEvent::Error {
                                session_id: None,
                                error: high_risk_err,
                            });
                        }
                        Ok(None) => {}
                    }
                }
            }
        }
        res
    }

    pub fn ensure_wake_listener_started(&mut self) -> Result<(), String> {
        if !self.wake_word.is_enabled() || self.wake_word.is_muted() {
            return Ok(());
        }
        if self.wake_recorder.is_none() {
            let rec = AudioCaptureHandle::new(None)?;
            rec.start()?;
            self.wake_recorder = Some(rec);
        }
        Ok(())
    }

    pub fn stop_wake_listener(&mut self) {
        if let Some(rec) = self.wake_recorder.take() {
            let _ = rec.stop();
        }
    }

    /// Poll the low-CPU wake-word listener. Returns `Some("hey dex")` or `Some("stop")`.
    /// Keeps `"stop"` and pending voice approvals audible even while a task is running
    /// (`Transcribing`, `Routing`, or `Idle`), only pausing during `Listening` when
    /// the main session recorder owns the microphone.
    pub fn poll_wake_listener(&mut self) -> Option<String> {
        if !self.wake_word.is_enabled() || self.wake_word.is_muted() {
            self.stop_wake_listener();
            return None;
        }
        let state = self.get_state();
        if state == VoiceState::Listening {
            return None;
        }
        let rec = self.wake_recorder.as_mut()?;
        if rec.is_stream_dead() || rec.is_capped() {
            self.stop_wake_listener();
            return None;
        }
        let chunk = rec.drain_new();
        if chunk.is_empty() {
            return None;
        }
        self.pre_roll.push(&chunk);
        let res = self.process_wake_chunk(&chunk);
        if res.detected {
            if let Some(kw) = res.keyword {
                if kw == "stop" {
                    let _ = self.event_tx.send(VoiceEvent::WakeWordDetected {
                        keyword: kw.clone(),
                    });
                    return Some(kw);
                }
                if kw.starts_with("approval:") {
                    // Already resolved & emitted in process_wake_chunk_with_approvals.
                    return None;
                }
                if state == VoiceState::Idle {
                    let _ = self.event_tx.send(VoiceEvent::WakeWordDetected {
                        keyword: kw.clone(),
                    });
                    return Some(kw);
                }
            }
        }
        None
    }

    pub fn barge_in_stop(&mut self) {
        crate::voice::tts::stop_speaking();
        self.cancel_session();
    }

    pub fn subscribe(&self) -> broadcast::Receiver<VoiceEvent> {
        self.event_tx.subscribe()
    }

    pub fn get_state(&self) -> VoiceState {
        self.current_state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Shared handles for lock-free cancel/state fast paths (see
    /// commands::voice::cancel_dictation). The pipeline mutex is held for
    /// the whole stop_session processing (ASR + LLM + tools), so cancel
    /// must be able to signal through these Arcs without queueing behind it.
    pub fn cancel_handles(&self) -> (Arc<AtomicBool>, Arc<std::sync::Mutex<VoiceState>>) {
        (self.cancel_requested.clone(), self.current_state.clone())
    }

    /// Cheap synchronous check used by the 40 ms silence ticker so it can
    /// sleep for longer while no session is listening (idle CPU/battery).
    pub fn is_listening(&self) -> bool {
        matches!(*self.current_state.lock().unwrap_or_else(|e| e.into_inner()), VoiceState::Listening)
    }

    pub fn start_session(
        &mut self,
        mode: DictationMode,
        session_type: VoiceSessionType,
    ) -> Result<String, String> {
        let mut state_guard = self.current_state.lock().unwrap_or_else(|e| e.into_inner());
        if *state_guard != VoiceState::Idle && *state_guard != VoiceState::Cancelled && *state_guard != VoiceState::Error {
            return Err("Voice session already in progress".to_string());
        }

        let session_id = uuid::Uuid::new_v4().to_string();
        self.cancel_requested.store(false, Ordering::SeqCst);

        // A stream that died in a previous session stays dead on the same
        // handle (dead flag latched): drop and recreate it instead of
        // starting every later session on a corpse.
        if self
            .recorder
            .as_ref()
            .is_some_and(|r| r.is_stream_dead())
        {
            self.recorder = None;
        }
        if self.recorder.is_none() {
            self.recorder = AudioCaptureHandle::new(None).ok();
        }

        let recorder = self
            .recorder
            .as_mut()
            .ok_or_else(|| "No microphone or audio input device available".to_string())?;

        recorder.start()?;

        // Bind injection to the window focused at session start.
        let fg = crate::native::win32::foreground_window();
        *self.inject_bound_hwnd.lock().unwrap_or_else(|e| e.into_inner()) =
            fg.as_ref().map(|b| b.hwnd);
        *self.inject_bound_app.lock().unwrap_or_else(|e| e.into_inner()) =
            fg.as_ref().map(|b| b.process_name.clone());

        self.pending_pre_roll = if matches!(
            session_type,
            VoiceSessionType::Dictation | VoiceSessionType::Command
        ) {
            self.pre_roll.take_all()
        } else {
            self.pre_roll.clear();
            Vec::new()
        };

        if session_type == VoiceSessionType::Command {
            let selected = self.injector.capture_selected_text().unwrap_or_default();
            *self.command_selection.lock().unwrap_or_else(|e| e.into_inner()) = Some(selected);
        } else {
            *self.command_selection.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }

        *state_guard = VoiceState::Listening;
        *self.current_session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session_id.clone());
        *self.current_mode.lock().unwrap_or_else(|e| e.into_inner()) = Some(mode.clone());
        *self.current_type.lock().unwrap_or_else(|e| e.into_inner()) = session_type;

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
            session_type,
        });

        Ok(session_id)
    }

    pub fn poll_toggle_silence(&mut self) -> bool {
        let state = self.get_state();
        if state != VoiceState::Listening {
            return false;
        }

        // Dead/capped stream finalizes in EVERY mode (previously only
        // Toggle, via the detector branch — PTT/Continuous silently
        // truncated on a dead stream until manual stop).
        if let Some(recorder) = &self.recorder {
            if recorder.is_stream_dead() {
                log::warn!(target: "voice", "Audio capture stream disconnected or died; finalizing session.");
                return true;
            }
            if recorder.is_capped() {
                log::warn!(target: "voice", "Recording reached the maximum duration cap; finalizing session.");
                return true;
            }
        }

        if let (Some(ref mut recorder), Some(ref mut detector)) =
            (&mut self.recorder, &mut self.silence_detector)
        {
            let chunk = recorder.drain_new();
            if !chunk.is_empty() {
                let (db, level) = recorder.get_live_level();
                if let Some(ref session_id) = *self.current_session.lock().unwrap_or_else(|e| e.into_inner()) {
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

    /// Paste the latest dictation entry from local history into the active window.
    pub fn paste_last_dictation(&self) -> Result<String, String> {
        let entry = self
            .history
            .latest()
            .ok_or_else(|| "No previous dictation in history".to_string())?;
        if is_focused_password_field() {
            return Err("Refusing to paste into a password field".to_string());
        }
        let fg = crate::native::win32::foreground_window();
        let terminal_shift = AppWritingStyle::is_terminal(fg.as_ref().map(|b| b.process_name.as_str()));
        self.injector
            .inject_with_options(&entry.final_text, terminal_shift)?;
        Ok(entry.final_text)
    }

    /// Build a StopContext for headless integration tests without opening a
    /// physical WASAPI microphone, and transition state to Routing.
    pub fn begin_assistant_context_for_test(&mut self) -> StopContext {
        self.begin_context_for_test(VoiceSessionType::Assistant, VoiceState::Routing)
    }

    /// Build a Dictation or Command StopContext for headless integration tests.
    pub fn begin_dictation_context_for_test(&mut self, bound_hwnd: Option<isize>) -> StopContext {
        *self.inject_bound_hwnd.lock().unwrap_or_else(|e| e.into_inner()) = bound_hwnd;
        self.begin_context_for_test(VoiceSessionType::Dictation, VoiceState::Transcribing)
    }

    fn begin_context_for_test(
        &mut self,
        session_type: VoiceSessionType,
        state: VoiceState,
    ) -> StopContext {
        let session_id = uuid::Uuid::new_v4().to_string();
        *self.current_state.lock().unwrap_or_else(|e| e.into_inner()) = state;
        *self.current_session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session_id.clone());
        *self.current_mode.lock().unwrap_or_else(|e| e.into_inner()) = Some(DictationMode::Toggle);
        *self.current_type.lock().unwrap_or_else(|e| e.into_inner()) = session_type;
        self.cancel_requested.store(false, Ordering::SeqCst);

        StopContext {
            session_id,
            session_type,
            recorder: None,
            pending_pre_roll: std::mem::take(&mut self.pending_pre_roll),
            asr: Arc::clone(&self.asr),
            parakeet: Arc::clone(&self.parakeet),
            cleanup: self.cleanup.clone(),
            history: self.history.clone(),
            injector: self.injector.clone(),
            profile: self.profile.clone(),
            dictionary: self.dictionary.clone(),
            runtime: self.runtime.clone(),
            tools: Arc::clone(&self.tools),
            event_tx: self.event_tx.clone(),
            current_state: Arc::clone(&self.current_state),
            current_session: Arc::clone(&self.current_session),
            current_mode: Arc::clone(&self.current_mode),
            current_type: Arc::clone(&self.current_type),
            cancel_requested: Arc::clone(&self.cancel_requested),
            inject_bound_hwnd: Arc::clone(&self.inject_bound_hwnd),
            inject_bound_app: Arc::clone(&self.inject_bound_app),
            command_selection: Arc::clone(&self.command_selection),
            vad_threshold_db: self.vad_threshold_db,
            last_injected_len: self.last_injected_len,
            assistant_wait_timeout: self.assistant_wait_timeout,
        }
    }

    /// Compatibility wrapper (integration tests drive deterministic actions
    /// directly on the pipeline): build a short-lived StopContext from
    /// cloned services and delegate.
    pub async fn execute_deterministic_action(
        &mut self,
        action: DeterministicAction,
    ) -> Result<String, String> {
        let ctx = StopContext {
            session_id: String::new(),
            session_type: VoiceSessionType::Dictation,
            recorder: None,
            pending_pre_roll: Vec::new(),
            asr: Arc::clone(&self.asr),
            parakeet: Arc::clone(&self.parakeet),
            cleanup: self.cleanup.clone(),
            history: self.history.clone(),
            injector: self.injector.clone(),
            profile: self.profile.clone(),
            dictionary: self.dictionary.clone(),
            runtime: self.runtime.clone(),
            tools: Arc::clone(&self.tools),
            event_tx: self.event_tx.clone(),
            current_state: Arc::clone(&self.current_state),
            current_session: Arc::clone(&self.current_session),
            current_mode: Arc::clone(&self.current_mode),
            current_type: Arc::clone(&self.current_type),
            cancel_requested: Arc::clone(&self.cancel_requested),
            inject_bound_hwnd: Arc::clone(&self.inject_bound_hwnd),
            inject_bound_app: Arc::clone(&self.inject_bound_app),
            command_selection: Arc::clone(&self.command_selection),
            vad_threshold_db: self.vad_threshold_db,
            last_injected_len: self.last_injected_len,
            assistant_wait_timeout: self.assistant_wait_timeout,
        };
        let result = ctx.execute_deterministic_action(action).await;
        self.last_injected_len = ctx.last_injected_len;
        result
    }

    /// Phase 1 of stop (brief &mut, no processing): claim the session,
    /// flip state to Transcribing, and hand the recorder + cloned services
    /// to a StopContext that runs the long ASR/LLM/tool processing WITHOUT
    /// holding the pipeline mutex (callers drop their guard), so cancel,
    /// status reads, and new sessions are never queued behind processing.
    pub fn begin_stop(&mut self) -> Result<Option<StopContext>, String> {
        let (session_id, session_type) = {
            let s_guard = self.current_session.lock().unwrap_or_else(|e| e.into_inner());
            let t_guard = self.current_type.lock().unwrap_or_else(|e| e.into_inner());
            let Some(sid) = s_guard.clone() else {
                return Ok(None);
            };
            (sid, *t_guard)
        };

        {
            let mut state_guard = self.current_state.lock().unwrap_or_else(|e| e.into_inner());
            if *state_guard != VoiceState::Listening {
                return Ok(None);
            }
            *state_guard = VoiceState::Transcribing;
        }
        self.silence_detector = None;

        let recorder = self.recorder.take();
        if recorder.is_none() {
            return Err(self.fail_session(&session_id, "Recorder unavailable".to_string()));
        }

        Ok(Some(StopContext {
            session_id,
            session_type,
            recorder,
            pending_pre_roll: std::mem::take(&mut self.pending_pre_roll),
            asr: Arc::clone(&self.asr),
            parakeet: Arc::clone(&self.parakeet),
            cleanup: self.cleanup.clone(),
            history: self.history.clone(),
            injector: self.injector.clone(),
            profile: self.profile.clone(),
            dictionary: self.dictionary.clone(),
            runtime: self.runtime.clone(),
            tools: Arc::clone(&self.tools),
            event_tx: self.event_tx.clone(),
            current_state: Arc::clone(&self.current_state),
            current_session: Arc::clone(&self.current_session),
            current_mode: Arc::clone(&self.current_mode),
            current_type: Arc::clone(&self.current_type),
            cancel_requested: Arc::clone(&self.cancel_requested),
            inject_bound_hwnd: Arc::clone(&self.inject_bound_hwnd),
            inject_bound_app: Arc::clone(&self.inject_bound_app),
            command_selection: Arc::clone(&self.command_selection),
            vad_threshold_db: self.vad_threshold_db,
            last_injected_len: std::mem::take(&mut self.last_injected_len),
            assistant_wait_timeout: self.assistant_wait_timeout,
        }))
    }

    /// Phase 3 of stop (brief &mut): fold ctx-mutated counters back in.
    pub fn finish_stop(&mut self, ctx: StopContext) {
        self.last_injected_len = ctx.last_injected_len;
    }

    /// Compatibility wrapper: begin + process + finish under the caller's
    /// lock. Prefer the split phases at call sites so processing runs
    /// lock-free.
    pub async fn stop_session(&mut self) -> Result<Option<String>, String> {
        let Some(mut ctx) = self.begin_stop()? else {
            return Ok(None);
        };
        let result = ctx.process().await;
        self.finish_stop(ctx);
        result
    }

    pub fn cancel_session(&mut self) {
        let (session_id, current_state) = {
            let session_guard = self.current_session.lock().unwrap_or_else(|e| e.into_inner());
            let state_guard = self.current_state.lock().unwrap_or_else(|e| e.into_inner());
            (session_guard.clone(), state_guard.clone())
        };

        if current_state == VoiceState::Idle || current_state == VoiceState::Cancelled {
            return;
        }

        self.cancel_requested.store(true, Ordering::SeqCst);
        *self.current_state.lock().unwrap_or_else(|e| e.into_inner()) = VoiceState::CancellationRequested;

        // A StopContext is processing this utterance lock-free right now.
        // Do NOT reset state here: clearing the cancel flag + session
        // (the old behavior) let the in-flight process sail past its
        // cancellation checks, clobber a newer session, and inject after
        // the user pressed cancel. The context observes the flag at its
        // checkpoints and unwinds through its own handle_cancelled.
        if matches!(
            current_state,
            VoiceState::Transcribing | VoiceState::Routing | VoiceState::Stopping
        ) {
            self.asr.cancel();
            return;
        }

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

    /// Execute a validated deterministic action through the central ToolRegistry
    fn handle_cancelled(&mut self, session_id: &str, reason: &str) {
        *self.current_state.lock().unwrap_or_else(|e| e.into_inner()) = VoiceState::Cancelled;
        let _ = self.event_tx.send(VoiceEvent::Cancelled {
            session_id: session_id.to_string(),
            reason: reason.to_string(),
        });
        self.reset_state();
    }

    fn reset_state(&mut self) {
        *self.current_state.lock().unwrap_or_else(|e| e.into_inner()) = VoiceState::Idle;
        *self.current_session.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.current_mode.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.current_type.lock().unwrap_or_else(|e| e.into_inner()) = VoiceSessionType::Dictation;
        *self.inject_bound_hwnd.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.silence_detector = None;
        self.cancel_requested.store(false, Ordering::SeqCst);
    }

    /// Ownership-checked reset after a processing panic: only clears
    /// state if the panicked session is still the current one, so a
    /// stale context can never clobber a newer session.
    pub fn fail_stop_panic(&mut self, session_id: &str, err: String) {
        let owned = matches!(
            self.current_session.lock().unwrap_or_else(|e| e.into_inner()).as_deref(),
            Some(id) if id == session_id
        );
        if owned {
            self.reset_state();
        }
        let _ = self.event_tx.send(VoiceEvent::Error {
            session_id: Some(session_id.to_string()),
            error: err,
        });
    }

    /// Reset state, emit a VoiceEvent::Error, and return the error string
    /// for propagation. Every error exit from stop_session must go through
    /// here — bare `?` left the state machine stuck in Routing/Transcribing
    /// and bricked voice ("already in progress") until restart.
    fn fail_session(&mut self, session_id: &str, err: String) -> String {
        self.reset_state();
        let _ = self.event_tx.send(VoiceEvent::Error {
            session_id: Some(session_id.to_string()),
            error: err.clone(),
        });
        err
    }
}

/// Owned processing context for one stop_session utterance. Created by
/// VoicePipeline::begin_stop under a brief lock, then processed with no
/// pipeline lock held. Field names deliberately mirror VoicePipeline so
/// the processing body moved here unchanged.
pub struct StopContext {
    session_id: String,
    session_type: VoiceSessionType,
    recorder: Option<AudioCaptureHandle>,
    pending_pre_roll: Vec<f32>,
    asr: Arc<dyn AsrEngine>,
    parakeet: Arc<ParakeetEngine>,
    cleanup: CleanupModelRunner,
    history: DictationHistory,
    injector: TextInjector,
    profile: LanguageProfile,
    dictionary: PersonalDictionary,
    runtime: Option<Arc<ExecutionRuntime>>,
    tools: Arc<ToolRegistry>,
    event_tx: broadcast::Sender<VoiceEvent>,
    current_state: Arc<std::sync::Mutex<VoiceState>>,
    current_session: Arc<std::sync::Mutex<Option<String>>>,
    current_mode: Arc<std::sync::Mutex<Option<DictationMode>>>,
    current_type: Arc<std::sync::Mutex<VoiceSessionType>>,
    cancel_requested: Arc<AtomicBool>,
    inject_bound_hwnd: Arc<std::sync::Mutex<Option<isize>>>,
    inject_bound_app: Arc<std::sync::Mutex<Option<String>>>,
    command_selection: Arc<std::sync::Mutex<Option<String>>>,
    vad_threshold_db: f32,
    last_injected_len: usize,
    assistant_wait_timeout: std::time::Duration,
}

impl StopContext {
    /// Session id this context owns (for panic-path recovery in callers).
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    fn reset_state(&mut self) {
        // Ownership check: a stale context finishing late must never
        // clear a NEWER session's state (the cross-session clobber the
        // cancel race used to enable).
        let owned = matches!(
            self.current_session.lock().unwrap_or_else(|e| e.into_inner()).as_deref(),
            Some(id) if id == self.session_id
        );
        if !owned {
            return;
        }
        *self.current_state.lock().unwrap_or_else(|e| e.into_inner()) = VoiceState::Idle;
        *self.current_session.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.current_mode.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.current_type.lock().unwrap_or_else(|e| e.into_inner()) = VoiceSessionType::Dictation;
        *self.inject_bound_hwnd.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.cancel_requested.store(false, Ordering::SeqCst);
    }

    /// True when the foreground window moved away from the session-start
    /// binding (dictation would land in the wrong application).
    fn foreground_changed(&self) -> bool {
        let bound = *self.inject_bound_hwnd.lock().unwrap_or_else(|e| e.into_inner());
        match bound {
            Some(hwnd) => crate::native::win32::foreground_window()
                .map(|b| b.hwnd != hwnd)
                .unwrap_or(true),
            None => false,
        }
    }

    fn fail_session(&mut self, session_id: &str, err: String) -> String {
        self.reset_state();
        let _ = self.event_tx.send(VoiceEvent::Error {
            session_id: Some(session_id.to_string()),
            error: err.clone(),
        });
        err
    }

    fn handle_cancelled(&mut self, session_id: &str, reason: &str) {
        *self.current_state.lock().unwrap_or_else(|e| e.into_inner()) = VoiceState::Cancelled;
        let _ = self.event_tx.send(VoiceEvent::Cancelled {
            session_id: session_id.to_string(),
            reason: reason.to_string(),
        });
        self.reset_state();
    }
    pub async fn process(&mut self) -> Result<Option<String>, String> {
        let session_id = self.session_id.clone();

        let mut metrics = VoiceLatencyMetrics::default();
        let finalization_start = Instant::now();

        let mut raw_samples = std::mem::take(&mut self.pending_pre_roll);
        let captured = match self.recorder.take() {
            Some(rec) => match rec.stop() {
                Ok(samples) => samples,
                Err(e) => return Err(self.fail_session(&session_id, e)),
            },
            None => {
                return Err(self.fail_session(
                    &session_id,
                    "Recorder unavailable".to_string(),
                ))
            }
        };
        raw_samples.extend_from_slice(&captured);

        metrics.capture_finalization_ms = finalization_start.elapsed().as_millis() as u64;

        if self.cancel_requested.load(Ordering::SeqCst) {
            self.handle_cancelled(&session_id, "User requested cancellation");
            return Ok(None);
        }

        // Barge-in / voice "stop" command stops TTS and cancels active execution.
        // 1. VAD silence trimming (echo suppression is handled via playback-gating)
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

        // 2. ASR Decode (Parakeet via transcribe.cpp when installed, else fallback AsrEngine)
        let asr_start = Instant::now();
        let use_parakeet = self.parakeet.is_installed();
        if use_parakeet {
            self.parakeet.set_vocabulary(self.dictionary.list_terms());
        }
        let asr_engine: Arc<dyn AsrEngine> = if use_parakeet {
            Arc::clone(&self.parakeet) as Arc<dyn AsrEngine>
        } else {
            Arc::clone(&self.asr)
        };
        let audio_vec = trimmed_audio.to_vec();
        let cancel_flag = Arc::clone(&self.cancel_requested);

        let lang = self.profile.language.clone();
        let transcript_result = match tokio::task::spawn_blocking(move || {
            if cancel_flag.load(Ordering::SeqCst) {
                return Err("Cancelled before ASR decode".to_string());
            }
            // The persisted language profile must actually reach ASR
            // (it was previously dropped: options were always default).
            let opts = AsrOptions {
                language: if lang.trim().is_empty() {
                    None
                } else {
                    Some(lang)
                },
                ..AsrOptions::default()
            };
            asr_engine.transcribe(&audio_vec, &opts)
        })
        .await
        {
            Ok(r) => r,
            Err(e) => {
                return Err(self.fail_session(
                    &session_id,
                    format!("ASR worker task panicked: {e}"),
                ))
            }
        };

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

        // Cancellation checkpoint before any routing/injection work: a
        // cancel pressed during ASR must stop the utterance here, not
        // after tools ran or text was pasted.
        if self.cancel_requested.load(Ordering::SeqCst) {
            self.handle_cancelled(&session_id, "User requested cancellation");
            return Ok(None);
        }

        self.process_decoded_transcript(transcript, duration_sec, metrics)
            .await
    }

    /// Process an already-decoded transcript through routing, execution,
    /// late-completion watching, or dictation injection.
    pub async fn process_decoded_transcript(
        &mut self,
        transcript: crate::voice::asr::Transcript,
        duration_sec: f32,
        mut metrics: VoiceLatencyMetrics,
    ) -> Result<Option<String>, String> {
        let session_id = self.session_id.clone();
        let session_type = self.session_type;

        // Barge-in / voice "stop" command stops TTS and cancels active execution
        // ONLY in Assistant/Command sessions; dictated text is never executed as a command.
        if session_type != VoiceSessionType::Dictation
            && crate::voice::wakeword::WakeWordEngine::is_stop_command(&transcript.text)
        {
            crate::voice::tts::stop_speaking();
            if let Some(ref rt) = self.runtime {
                let _ = rt.cancel_all_active().await;
            }
            self.handle_cancelled(&session_id, "Voice stop command");
            return Ok(None);
        }

        // -------------------------------------------------------------
        // BRANCH C: COMMAND MODE (Select text -> speak instruction -> replace)
        // -------------------------------------------------------------
        if session_type == VoiceSessionType::Command {
            let selected = self
                .command_selection
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
                .unwrap_or_default();
            if selected.trim().is_empty() {
                return Err(self.fail_session(
                    &session_id,
                    "No text was selected for Command Mode".to_string(),
                ));
            }
            if self.foreground_changed() {
                return Err(self.fail_session(
                    &session_id,
                    "Focus changed during Command Mode; refusing to replace in the wrong window"
                        .to_string(),
                ));
            }
            if is_focused_password_field() {
                return Err(self.fail_session(
                    &session_id,
                    "Refusing Command Mode paste into a password field".to_string(),
                ));
            }
            let llm = crate::engine::llm::LlmClient::from_settings();
            if !llm.is_configured() {
                return Err(self.fail_session(
                    &session_id,
                    "Local Holo model server is not configured for Command Mode".to_string(),
                ));
            }
            let instruction = transcript.text.trim();
            let prompt = format!(
                "Apply the user's editing instruction to <selected_text>. \
                 Output ONLY the replacement text with no quotes, markdown fences, or preamble.\n\
                 Instruction: {instruction}\n\n\
                 <selected_text>\n{selected}\n</selected_text>"
            );
            let rewritten = match tokio::time::timeout(
                std::time::Duration::from_secs(15),
                llm.answer_conversational_query(&prompt, ""),
            )
            .await
            {
                Ok(res) => res
                    .map_err(|e| self.fail_session(&session_id, format!("Command Mode failed: {e}")))?,
                Err(_) => {
                    return Err(self.fail_session(
                        &session_id,
                        "Command Mode timed out after 15s; original text was not modified".to_string(),
                    ));
                }
            };
            if self.cancel_requested.load(Ordering::SeqCst) {
                self.handle_cancelled(&session_id, "Cancelled during Command Mode");
                return Ok(None);
            }
            let replacement = rewritten.trim().to_string();
            if replacement.is_empty() {
                return Err(self.fail_session(
                    &session_id,
                    "Command Mode produced empty output".to_string(),
                ));
            }
            let app_process = self
                .inject_bound_app
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let terminal_shift = AppWritingStyle::is_terminal(app_process.as_deref());
            self.injector
                .inject_with_options(&replacement, terminal_shift)
                .map_err(|e| self.fail_session(&session_id, format!("Command Mode paste failed: {e}")))?;
            let _ = self.event_tx.send(VoiceEvent::DictationInserted {
                session_id: session_id.clone(),
                inserted_text: replacement.clone(),
                method: "command_replace".to_string(),
                metrics,
            });
            self.reset_state();
            return Ok(Some(replacement));
        }

        // -------------------------------------------------------------
        // BRANCH A: VOICE ASSISTANT MODE (Deterministic Router OR Engine)
        // -------------------------------------------------------------
        if session_type == VoiceSessionType::Assistant {
            // If a low-risk approval request is pending, try resolving it by voice first.
            match crate::approval::ApprovalService::shared().resolve_voice_transcript(&transcript.text) {
                Ok(Some(dec)) => {
                    self.reset_state();
                    let msg = if dec.approved {
                        "Approved."
                    } else {
                        "Rejected."
                    };
                    let _ = self.event_tx.send(VoiceEvent::AssistantActionCompleted {
                        session_id: session_id.clone(),
                        action_text: "Voice approval".to_string(),
                        result_summary: msg.to_string(),
                        duration_ms: 0,
                    });
                    return Ok(Some(msg.to_string()));
                }
                Err(high_risk_err) => {
                    self.reset_state();
                    let _ = self.event_tx.send(VoiceEvent::Error {
                        session_id: Some(session_id.clone()),
                        error: high_risk_err.clone(),
                    });
                    return Ok(Some(high_risk_err));
                }
                Ok(None) => {}
            }

            *self.current_state.lock().unwrap_or_else(|e| e.into_inner()) = VoiceState::Routing;
            let route_start = Instant::now();
            let routing = VoiceRouter::route(&transcript.text);

            match routing {
                RoutingDecision::Deterministic {
                    action,
                    confirmation_message,
                } => {
                    let _ = self.event_tx.send(VoiceEvent::AssistantActionStarted {
                        session_id: session_id.clone(),
                        action_text: confirmation_message.clone(),
                        is_deterministic: true,
                    });

                    // Execute validated tool
                    let summary = match self.execute_deterministic_action(action).await {
                        Ok(s) => s,
                        Err(e) => return Err(self.fail_session(&session_id, e)),
                    };
                    let duration_ms = route_start.elapsed().as_millis() as u64;

                    let _ = self.event_tx.send(VoiceEvent::AssistantActionCompleted {
                        session_id: session_id.clone(),
                        action_text: confirmation_message.clone(),
                        result_summary: summary.clone(),
                        duration_ms,
                    });

                    self.reset_state();
                    return Ok(Some(summary));
                }
                RoutingDecision::ExecutionEngine { prompt } => {
                    let is_instruction = VoiceRouter::is_instruction(&prompt);

                    if is_instruction {
                        let _ = self.event_tx.send(VoiceEvent::AssistantActionStarted {
                            session_id: session_id.clone(),
                            action_text: format!("Working on: {prompt}"),
                            is_deterministic: false,
                        });

                        if let Some(ref runtime) = self.runtime {
                            let mut rx = runtime.subscribe();
                            let exec_id = match runtime.start_execution(prompt.clone()).await {
                                Ok(id) => id,
                                Err(e) => return Err(self.fail_session(&session_id, e)),
                            };

                            let mut completion: Option<String> = None;
                            let mut failure: Option<String> = None;
                            let wait_start = Instant::now();

                            while wait_start.elapsed() < self.assistant_wait_timeout {
                                // Voice cancel must also stop the STARTED
                                // execution, not just abandon the wait.
                                if self.cancel_requested.load(Ordering::SeqCst) {
                                    let _ = runtime.cancel_execution(&exec_id).await;
                                    self.handle_cancelled(&session_id, "User requested cancellation");
                                    return Ok(None);
                                }
                                match tokio::time::timeout(tokio::time::Duration::from_millis(500), rx.recv()).await {
                                    Ok(Ok(crate::engine::ExecutionEvent::ExecutionCompleted {
                                        execution_id,
                                        final_answer,
                                        ..
                                    })) if execution_id == exec_id => {
                                        completion = Some(final_answer);
                                        break;
                                    }
                                    Ok(Ok(crate::engine::ExecutionEvent::ExecutionFailed {
                                        execution_id,
                                        error,
                                        ..
                                    })) if execution_id == exec_id => {
                                        failure = Some(error);
                                        break;
                                    }
                                    Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => {
                                        // Fell behind: resubscribe fresh instead
                                        // of busy-looping on the dead receiver.
                                        rx = runtime.subscribe();
                                    }
                                    _ => {}
                                }
                            }

                            // A FAILED run is not a completion: emit an
                            // Error event (spoken text still returned below
                            // so the user hears what happened).
                            if let Some(error) = failure {
                                let _ = self.event_tx.send(VoiceEvent::Error {
                                    session_id: Some(session_id.clone()),
                                    error: format!("Command failed: {error}"),
                                });
                                self.reset_state();
                                return Ok(Some(format!("Command failed: {error}")));
                            }

                            // Timeout without a terminal event is NOT
                            // completion: the run is still going in the
                            // background. Keep watching for its eventual
                            // completion/failure so the user hears the result,
                            // and inform the user it's running in the background.
                            let final_answer_str = match completion {
                                Some(ans) => ans,
                                None => {
                                    spawn_late_execution_watcher(
                                        Arc::clone(runtime),
                                        rx,
                                        exec_id.clone(),
                                        session_id.clone(),
                                        prompt.clone(),
                                        route_start,
                                        self.event_tx.clone(),
                                    );
                                    format!(
                                        "Task '{prompt}' is still running in the background; follow its progress in Chat."
                                    )
                                }
                            };

                            let duration_ms = route_start.elapsed().as_millis() as u64;
                            let _ = self.event_tx.send(VoiceEvent::AssistantActionCompleted {
                                session_id: session_id.clone(),
                                action_text: prompt.clone(),
                                result_summary: final_answer_str.clone(),
                                duration_ms,
                            });

                            self.reset_state();
                            return Ok(Some(final_answer_str));
                        } else {
                            let _ = self.event_tx.send(VoiceEvent::Error {
                                session_id: Some(session_id.clone()),
                                error: "Execution runtime not attached".to_string(),
                            });
                            self.reset_state();
                            return Err("Execution runtime not attached".to_string());
                        }
                    }

                    let _ = self.event_tx.send(VoiceEvent::AssistantActionStarted {
                        session_id: session_id.clone(),
                        action_text: "Thinking...".to_string(),
                        is_deterministic: false,
                    });

                    let llm = crate::engine::llm::LlmClient::from_settings();
                    let sys_stats = crate::native::win32::get_system_stats();
                    let temp_str = sys_stats
                        .cpu_temp_c
                        .map(|t| format!("({:.1}°C)", t))
                        .unwrap_or_default();
                    let context_info = format!(
                        "CPU: {:.1}% {}, RAM: {}MB/{}MB",
                        sys_stats.cpu_usage_pct, temp_str, sys_stats.memory_used_mb, sys_stats.memory_total_mb
                    );

                    let mut answered = false;
                    let mut final_response = String::new();
                    let mut llm_error: Option<String> = None;

                    if llm.is_configured() {
                        match llm.answer_conversational_query(&prompt, &context_info).await {
                            Ok(answer) => {
                                if self.cancel_requested.load(Ordering::SeqCst) {
                                    self.handle_cancelled(&session_id, "User requested cancellation");
                                    return Ok(None);
                                }
                                let duration_ms = route_start.elapsed().as_millis() as u64;
                                let clean_answer = answer.trim().to_string();

                                let _ = self.event_tx.send(VoiceEvent::AssistantActionCompleted {
                                    session_id: session_id.clone(),
                                    action_text: prompt.clone(),
                                    result_summary: clean_answer.clone(),
                                    duration_ms,
                                });

                                final_response = clean_answer;
                                answered = true;
                            }
                            Err(e) => {
                                llm_error = Some(e);
                            }
                        }
                    }

                    // A configured LLM that ERRORED must not silently fall
                    // through to starting a full execution for what was a
                    // conversational question.
                    if !answered {
                        if let Some(e) = llm_error {
                            return Err(self.fail_session(
                                &session_id,
                                format!("Assistant query failed: {e}"),
                            ));
                        }
                    }

                    if !answered {
                        if let Some(ref runtime) = self.runtime {
                            let rx = runtime.subscribe();
                            let exec_id = match runtime.start_execution(prompt.clone()).await {
                                Ok(id) => id,
                                Err(e) => return Err(self.fail_session(&session_id, e)),
                            };
                            spawn_late_execution_watcher(
                                Arc::clone(runtime),
                                rx,
                                exec_id.clone(),
                                session_id.clone(),
                                prompt.clone(),
                                route_start,
                                self.event_tx.clone(),
                            );
                            let duration_ms = route_start.elapsed().as_millis() as u64;

                            let _ = self.event_tx.send(VoiceEvent::AssistantActionCompleted {
                                session_id: session_id.clone(),
                                action_text: format!("Started task ({exec_id})"),
                                result_summary: format!("I'm working on: {prompt}"),
                                duration_ms,
                            });
                            final_response = format!("Started execution run for {prompt}");
                        } else {
                            let _ = self.event_tx.send(VoiceEvent::Error {
                                session_id: Some(session_id.clone()),
                                error: "No AI provider configured and execution runtime not attached".to_string(),
                            });
                        }
                    }

                    self.reset_state();
                    return Ok(Some(final_response));
                }
            }
        }

        // -------------------------------------------------------------
        // BRANCH B: UNIVERSAL DICTATION MODE
        // -------------------------------------------------------------
        // Dictated text is never executed as a command; spoken commands like
        // "scratch that" are only checked if not disabled. Here we preserve
        // cancellation and focus/password gates, then run 3-layer cleanup.
        if self.cancel_requested.load(Ordering::SeqCst) {
            self.handle_cancelled(&session_id, "User requested cancellation");
            return Ok(None);
        }

        let release_started = Instant::now();
        let raw_text = transcript.text.trim().to_string();
        if raw_text.is_empty() {
            self.reset_state();
            let _ = self.event_tx.send(VoiceEvent::Cancelled {
                session_id: session_id.clone(),
                reason: "No speech content".to_string(),
            });
            return Ok(None);
        }

        let app_process = self
            .inject_bound_app
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let style = AppWritingStyle::from_process(app_process.as_deref());

        // Layer 1: Deterministic pass (fillers, spoken punctuation, dictionary, replacements, snippets)
        let format_start = Instant::now();
        let layer1_text = DictationFormatter::format_with_context(
            &raw_text,
            &self.profile,
            Some(&self.dictionary),
            app_process.as_deref(),
            None,
        );
        // Layer 2: Local cleanup model (or deterministic style fallback)
        let layer2_text = self.cleanup.clean_layer2(&layer1_text, style);

        // Layer 3: Optional Holo "Polish" (off by default, hard deadline)
        let settings = crate::state::settings::load_settings();
        let (final_text, polish_used) = if settings.dictation_polish_enabled {
            let vocab = self.dictionary.list_terms();
            polish_with_holo(
                &layer2_text,
                &vocab,
                style,
                settings.dictation_polish_timeout_ms,
            )
            .await
        } else {
            (layer2_text.clone(), false)
        };
        metrics.formatting_ms = format_start.elapsed().as_millis() as u64;

        if final_text.trim().is_empty() {
            self.reset_state();
            let _ = self.event_tx.send(VoiceEvent::Cancelled {
                session_id: session_id.clone(),
                reason: "No speech content after formatting".to_string(),
            });
            return Ok(None);
        }

        if self.cancel_requested.load(Ordering::SeqCst) {
            self.handle_cancelled(&session_id, "User requested cancellation");
            return Ok(None);
        }

        let engine_name = if self.parakeet.is_installed() {
            "parakeet".to_string()
        } else {
            self.asr.name().to_string()
        };
        let backend_name = if self.parakeet.is_installed() {
            self.parakeet.status().active_backend
        } else {
            "cpu".to_string()
        };

        let _ = self.event_tx.send(VoiceEvent::TranscriptionReady {
            session_id: session_id.clone(),
            transcript: final_text.clone(),
            engine: engine_name.clone(),
            duration_sec,
        });

        // Focus & password field gates: never paste into wrong window or password field;
        // always retain in local history so nothing is lost.
        let skip_reason = if self.foreground_changed() {
            Some("Focus changed during dictation; saved to history instead of pasting".to_string())
        } else if is_focused_password_field() {
            Some("Focused control is a password field; saved to history instead of pasting".to_string())
        } else {
            None
        };

        if let Some(reason) = skip_reason {
            let release_to_paste_ms = release_started.elapsed().as_millis() as u64;
            let _ = self.history.record(DictationHistoryEntry {
                id: session_id.clone(),
                timestamp_ms: now_ms(),
                raw_text,
                layer1_text,
                layer2_text,
                final_text,
                app_process,
                model: engine_name,
                backend: backend_name,
                release_to_paste_ms,
                polish_used,
                pasted: false,
                skip_reason: Some(reason.clone()),
            });
            return Err(self.fail_session(&session_id, reason));
        }

        // 5. Text Injection into active window (Ctrl+Shift+V for terminals, never auto-Enter)
        let inject_start = Instant::now();
        let terminal_shift = AppWritingStyle::is_terminal(app_process.as_deref());
        if let Err(e) = self.injector.inject_with_options(&final_text, terminal_shift) {
            let release_to_paste_ms = release_started.elapsed().as_millis() as u64;
            let _ = self.history.record(DictationHistoryEntry {
                id: session_id.clone(),
                timestamp_ms: now_ms(),
                raw_text,
                layer1_text,
                layer2_text,
                final_text,
                app_process,
                model: engine_name,
                backend: backend_name,
                release_to_paste_ms,
                polish_used,
                pasted: false,
                skip_reason: Some(e.clone()),
            });
            return Err(self.fail_session(&session_id, format!("Text injection failed: {e}")));
        }
        metrics.injection_ms = inject_start.elapsed().as_millis() as u64;
        let release_to_paste_ms = release_started.elapsed().as_millis() as u64;

        let _ = self.history.record(DictationHistoryEntry {
            id: session_id.clone(),
            timestamp_ms: now_ms(),
            raw_text,
            layer1_text,
            layer2_text,
            final_text: final_text.clone(),
            app_process,
            model: engine_name,
            backend: backend_name,
            release_to_paste_ms,
            polish_used,
            pasted: true,
            skip_reason: None,
        });

        self.last_injected_len = final_text.chars().count();
        metrics.compute_total();

        let _ = self.event_tx.send(VoiceEvent::DictationInserted {
            session_id: session_id.clone(),
            inserted_text: final_text.clone(),
            method: if terminal_shift {
                "paste_terminal_shift".to_string()
            } else {
                "paste_with_restore".to_string()
            },
            metrics,
        });

        self.reset_state();
        Ok(Some(final_text))
    }

    pub async fn execute_deterministic_action(
        &self,
        action: DeterministicAction,
    ) -> Result<String, String> {
        // Every action here comes from the deterministic router, i.e. the
        // user literally spoke the command ("turn up the volume", "research
        // X"). That is the human approval decision, so dispatch through
        // `execute_approved`; the plain `execute` floor would otherwise
        // reject the Tier3 tools in this list (send_hotkey, hardware
        // control, deep research) that used to work by voice.
        match action {
            DeterministicAction::GetSystemStats => {
                let res = self
                    .tools
                    .execute_approved("get_system_stats", json!({}))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;

                if let Some(stats) = res.full_data.as_ref().and_then(|d| d.as_object()) {
                    let cpu_pct = stats.get("cpu_usage_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let temp_part = if let Some(temp) = stats.get("cpu_temp_c").and_then(|v| v.as_f64()) {
                        format!(" at {:.0}°C", temp)
                    } else {
                        String::new()
                    };
                    let mem_used = stats.get("memory_used_mb").and_then(|v| v.as_u64()).unwrap_or(0);
                    let mem_total = stats.get("memory_total_mb").and_then(|v| v.as_u64()).unwrap_or(1);
                    let mem_pct = (mem_used as f64 / mem_total as f64 * 100.0).round();
                    let battery_part = if let Some(bat) = stats.get("battery_pct").and_then(|v| v.as_u64()) {
                        format!(", battery is {}%", bat)
                    } else {
                        String::new()
                    };

                    Ok(format!(
                        "Your CPU is at {:.1}%{}{}, and memory usage is {}%.",
                        cpu_pct, temp_part, battery_part, mem_pct
                    ))
                } else {
                    Ok(format!("System stats: {}", res.summary))
                }
            }
            DeterministicAction::TakeScreenshot => {
                let res = self
                    .tools
                    .execute_approved("take_screenshot", json!({}))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(format!("Screenshot captured: {}", res.summary))
            }
            DeterministicAction::ListWindows => {
                let res = self
                    .tools
                    .execute_approved("list_windows", json!({}))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(format!("Active windows: {}", res.summary))
            }
            DeterministicAction::FocusApp { app_name } => {
                // Focus means FOCUS: never launch. (The combined arm used
                // to launch whenever the window was absent, so "focus X"
                // silently started X.)
                match self
                    .tools
                    .execute_approved("focus_window", json!({ "title": app_name }))
                    .await
                {
                    Ok(res) => Ok(format!("Focused {app_name}: {}", res.summary)),
                    Err(_) => Ok(format!(
                        "{app_name} isn't running, so there's nothing to focus. Say \"open {app_name}\" to launch it."
                    )),
                }
            }
            DeterministicAction::OpenApp { app_name } => {
                // First try to focus existing window (canonical key is
                // "title"; "title_query" was rejected by the tool, which
                // silently degraded every focus into a fresh launch).
                let focus_res = self
                    .tools
                    .execute_approved("focus_window", json!({ "title": app_name }))
                    .await;

                if let Ok(res) = focus_res {
                    return Ok(format!("Focused {app_name}: {}", res.summary));
                }

                // If not running, launch via the launch_app TOOL — but only
                // for autonomy-AllowAutonomous (friendly alias) names. The
                // direct win32 call bypassed the dangerous-name policy, so
                // a misheard/ambient "open powershell" launched a shell
                // with no approval anywhere in the path.
                let (_tier, decision) = crate::computer_use::AutonomyPolicy::current()
                    .evaluate_tool("launch_app", &json!({ "app_name": app_name }));
                match decision {
                    crate::computer_use::AutonomyDecision::AllowAutonomous
                    | crate::computer_use::AutonomyDecision::AllowWithCheckpoint => {
                        match self
                            .tools
                            .execute_approved("launch_app", json!({ "app_name": app_name }))
                            .await
                        {
                            Ok(res) => Ok(res.summary),
                            Err(e) => Ok(format!("Attempted to launch {app_name}: {e:?}")),
                        }
                    }
                    _ => Ok(format!(
                        "I can't launch '{app_name}' by voice — that's not a friendly app alias. Use the chat to approve it there."
                    )),
                }
            }
            DeterministicAction::CloseApp { app_name } => {
                // Tier4-blocked patterns never run by voice. (Tier3 close
                // via an exact spoken command in an assistant session is
                // the user's own instruction; WM_CLOSE still lets the app
                // prompt to save unsaved work.)
                let (_tier, decision) = crate::computer_use::AutonomyPolicy::current()
                    .evaluate_tool(
                        "computer_use",
                        &json!({ "primitive": "close_app", "app_name": app_name }),
                    );
                if matches!(
                    decision,
                    crate::computer_use::AutonomyDecision::Block { .. }
                ) {
                    return Ok(format!("I won't close '{app_name}' by voice — that request is blocked by policy."));
                }
                match crate::native::win32::close_window(&app_name) {
                    Ok(()) => Ok(format!("Closed {app_name}")),
                    Err(e) => Ok(format!("Could not close {app_name}: {e}")),
                }
            }
            DeterministicAction::ShowSomNumbers => {
                let res = self
                    .tools
                    .execute_approved("show_som_numbers", json!({}))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(format!("Numbers displayed: {}", res.summary))
            }
            DeterministicAction::ClickSomNumber { number } => {
                let res = self
                    .tools
                    .execute_approved("click_som_number", json!({ "badge_number": number }))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(format!("Clicked: {}", res.summary))
            }
            DeterministicAction::SnapWindow { direction } => {
                // Canonical tool key is "position" ("direction" was
                // rejected by the tool, breaking every voice snap).
                let res = self
                    .tools
                    .execute_approved("snap_window", json!({ "position": direction }))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(format!("Window snapped: {}", res.summary))
            }
            DeterministicAction::ControlHardware { setting, action, value } => {
                let mut args = json!({ "setting": setting, "action": action });
                if let Some(v) = value {
                    args["value"] = json!(v);
                }
                let res = self
                    .tools
                    .execute_approved("control_hardware_setting", args)
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(format!("Hardware updated: {}", res.summary))
            }
            DeterministicAction::VoiceTextEdit { action, .. } => {
                // The tool's contract key is "operation" (it previously
                // received "action" here and rejected every call).
                let args = json!({ "operation": action });
                let res = self
                    .tools
                    .execute_approved("voice_text_edit", args)
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(format!("Text edited: {}", res.summary))
            }
            DeterministicAction::ScrollMouse { delta_lines } => {
                let res = self
                    .tools
                    .execute_approved("scroll_mouse", json!({ "delta_lines": delta_lines }))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(res.summary)
            }
            DeterministicAction::SendHotkey { combination } => {
                let res = self
                    .tools
                    .execute_approved("send_hotkey", json!({ "combination": combination }))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(res.summary)
            }
            DeterministicAction::DeepResearch { topic } => {
                let res = self
                    .tools
                    .execute_approved("deep_research", json!({ "topic": topic }))
                    .await
                    .map_err(|e| format!("Tool error: {:?}", e))?;
                Ok(res.summary)
            }
            DeterministicAction::ExecuteSkill { skill_id, skill_name } => {
                // Destructive or high-impact skills NEVER execute directly by voice
                // without explicit on-screen approval.
                if matches!(skill_id.as_str(), "empty_recycle" | "sleep_pc") {
                    return Ok(format!(
                        "For safety, '{skill_name}' requires on-screen approval and won't run from voice alone. Confirm it in Dex."
                    ));
                }
                let mgr = crate::skills::SkillManager::shared();
                // Voice-path trust gate: spoken commands must not execute
                // downloaded catalog packs (created_by="system", ingested
                // from disk SKILL.md folders). Built-in presets and user-taught
                // skills OK; self-engineered scripts require on-screen review.
                let trusted = mgr
                    .get_skill(&skill_id)
                    .map(|s| matches!(s.created_by.as_str(), "preset" | "user"))
                    .unwrap_or(false);
                if !trusted {
                    return Ok(format!(
                        "Skill '{skill_name}' requires on-screen review/approval before running. Open Dex to run it."
                    ));
                }
                match mgr.execute_skill(&skill_id, None).await {
                    Ok(res) => {
                        if res.success {
                            Ok(format!("{skill_name} completed."))
                        } else {
                            let err_msg = if !res.stderr.is_empty() { res.stderr } else { res.stdout };
                            Ok(format!("{skill_name} encountered an issue: {err_msg}"))
                        }
                    }
                    Err(e) => Ok(format!("Failed to execute {skill_name}: {e}")),
                }
            }
            DeterministicAction::SelfEngineerSkill { intent, instruction } => {
                // Register-only: generated code is never executed unseen.
                // Running it requires the approval-gated execute_skill step
                // (or the Skills panel Run button after reviewing the code).
                let mgr = crate::skills::SkillManager::shared();
                let llm = crate::engine::llm::LlmClient::from_settings();
                match mgr.self_engineer(&intent, &instruction, &llm).await {
                    Ok(learned) => Ok(format!("I've created a skill for how to {}. It's registered as '{}' but hasn't run — review its script in the Skills panel, then run it from there to test it.", intent, learned.name)),
                    Err(e) => Ok(format!("Failed to self-engineer skill: {e}")),
                }
            }
            DeterministicAction::TaskContinuity { directive, instruction } => {
                use crate::voice::router::ContinuityDirective;
                match directive {
                    ContinuityDirective::StopOrPause => {
                        if let Some(ref runtime) = self.runtime {
                            match runtime.get_active_execution().await {
                                Some(active) => {
                                    return match runtime.cancel_execution(&active.id).await {
                                        Ok(()) => Ok(format!(
                                            "Stopped active operation '{}'.",
                                            active.goal
                                        )),
                                        Err(e) => Ok(format!(
                                            "Could not stop the active operation: {e}"
                                        )),
                                    };
                                }
                                None => return Ok("No active operation is running.".to_string()),
                            }
                        }
                        Ok("Execution runtime unavailable.".to_string())
                    }
                    ContinuityDirective::SwitchWindow => {
                        let _ = crate::native::win32::send_hotkey("Alt+Tab");
                        Ok("Switched to the other window.".to_string())
                    }
                    ContinuityDirective::ExplainCurrentAction => {
                        if let Some(ref runtime) = self.runtime {
                            if let Some(active) = runtime.get_active_execution().await {
                                return Ok(format!(
                                    "Current task '{}' is {:?} ({} steps).",
                                    active.goal,
                                    active.status,
                                    active.steps.len()
                                ));
                            }
                        }
                        Ok("No active task is currently running.".to_string())
                    }
                    ContinuityDirective::UndoLastAction => {
                        let _ = crate::native::win32::send_hotkey("Ctrl+Z");
                        Ok("Sent undo shortcut (Ctrl+Z).".to_string())
                    }
                    ContinuityDirective::ModifyLastAction | ContinuityDirective::ResumeOrContinue => {
                        if let Some(ref runtime) = self.runtime {
                            let exec_id = runtime.start_execution(instruction).await?;
                            Ok(format!("Updated task dispatched (execution {})", exec_id))
                        } else {
                            Ok("Execution runtime unavailable for task continuation.".to_string())
                        }
                    }
                }
            }
            DeterministicAction::Cancel => {
                if let Some(ref runtime) = self.runtime {
                    match runtime.get_active_execution().await {
                        Some(active) => {
                            return match runtime.cancel_execution(&active.id).await {
                                Ok(()) => Ok(format!(
                                    "Cancelled active operation '{}'.",
                                    active.goal
                                )),
                                Err(e) => Ok(format!("Could not cancel the active operation: {e}")),
                            };
                        }
                        None => return Ok("No active operation is running.".to_string()),
                    }
                }
                Ok("Execution runtime unavailable.".to_string())
            }
        }
    }
}

/// Watch a voice-started execution that outlived the initial 12s wait so its
/// eventual completion or failure is emitted as a VoiceEvent and spoken.
fn spawn_late_execution_watcher(
    runtime: Arc<ExecutionRuntime>,
    mut rx: broadcast::Receiver<crate::engine::ExecutionEvent>,
    exec_id: String,
    session_id: String,
    prompt: String,
    route_start: Instant,
    event_tx: broadcast::Sender<VoiceEvent>,
) {
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(crate::engine::ExecutionEvent::ExecutionCompleted {
                    execution_id,
                    final_answer,
                    ..
                }) if execution_id == exec_id => {
                    let _ = event_tx.send(VoiceEvent::AssistantActionCompleted {
                        session_id,
                        action_text: prompt,
                        result_summary: final_answer,
                        duration_ms: route_start.elapsed().as_millis() as u64,
                    });
                    break;
                }
                Ok(crate::engine::ExecutionEvent::ExecutionFailed {
                    execution_id,
                    error,
                    ..
                }) if execution_id == exec_id => {
                    let _ = event_tx.send(VoiceEvent::Error {
                        session_id: Some(session_id),
                        error: format!("Command failed: {error}"),
                    });
                    break;
                }
                Ok(crate::engine::ExecutionEvent::ExecutionCancelled {
                    execution_id,
                    ..
                }) if execution_id == exec_id => {
                    break;
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    rx = runtime.subscribe();
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                _ => {}
            }
        }
    });
}

#[cfg(test)]
mod phase3_tests {
    use super::*;
    use crate::voice::asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};

    struct FixtureAsr(&'static str);

    impl AsrEngine for FixtureAsr {
        fn name(&self) -> &'static str {
            "fixture"
        }
        fn capabilities(&self) -> AsrCapabilities {
            AsrCapabilities {
                supports_streaming: false,
                supports_vocabulary_bias: false,
                supports_language_detection: false,
                supports_gpu: false,
                supports_cancellation: true,
            }
        }
        fn transcribe(&self, _audio: &[f32], _options: &AsrOptions) -> Result<Transcript, String> {
            Ok(Transcript {
                text: self.0.to_string(),
                confidence: None,
                duration: std::time::Duration::from_millis(10),
                language: Some("en".to_string()),
            })
        }
        fn cancel(&self) {}
        fn warmup(&self) -> Result<(), String> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn voice_blocks_destructive_skills_and_reports_honest_cleanup_status() {
        let (mut pipeline, _rx) = VoicePipeline::new(Arc::new(FixtureAsr("hello")), -45.0, 600);

        for (id, name) in [("empty_recycle", "Empty Recycle Bin"), ("sleep_pc", "Sleep PC")] {
            let res = pipeline
                .execute_deterministic_action(DeterministicAction::ExecuteSkill {
                    skill_id: id.to_string(),
                    skill_name: name.to_string(),
                })
                .await
                .unwrap();
            assert!(
                res.contains("requires on-screen approval"),
                "skill {id} must require on-screen approval, got: {res}"
            );
        }

        assert!(!pipeline.cleanup.status().loaded);
        assert_eq!(
            pipeline.cleanup.clean_layer2("git status", AppWritingStyle::Literal),
            "git status"
        );
        assert_eq!(
            pipeline.cleanup.clean_layer2("hello world", AppWritingStyle::Formal),
            "Hello world."
        );
    }

    #[tokio::test]
    async fn polish_timeout_falls_back_cleanly_to_layer2() {
        let (out, used) = polish_with_holo("Keep literal text", &[], AppWritingStyle::Literal, 300).await;
        assert_eq!(out, "Keep literal text");
        assert!(!used);

        // Even with non-literal style, unreachable or unconfigured server returns layer2 unchanged.
        let (out2, used2) = polish_with_holo("hello world", &[], AppWritingStyle::Normal, 300).await;
        assert!(!used2);
        assert!(!out2.is_empty());
    }
}
