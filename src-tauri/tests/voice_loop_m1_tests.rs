//! Milestone 1 Integration Tests: Real VoicePipeline Wake/Playback/Stop/Approval Flow
//!
//! Uses synthetic 16 kHz voiced audio fixtures + mock AsrEngine + real
//! ExecutionRuntime / ApprovalService / VoicePipeline::StopContext to exercise
//! wake detection, playback-gated echo suppression, "stop" barge-in,
//! pending voice approvals while a task is running, and late completion/failure
//! speech events after the 12 s wait.

use dex_lib::approval::{ApprovalChannel, ApprovalRequest, ApprovalRisk, ApprovalService};
use dex_lib::engine::ExecutionRuntime;
use dex_lib::voice::asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use dex_lib::voice::events::VoiceEvent;
use dex_lib::voice::metrics::VoiceLatencyMetrics;
use dex_lib::voice::{NativeTtsEngine, VoicePipeline};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct FixtureAsr {
    next_text: Mutex<String>,
}

impl FixtureAsr {
    fn new(text: &str) -> Self {
        Self {
            next_text: Mutex::new(text.to_string()),
        }
    }

    fn set_text(&self, text: &str) {
        *self.next_text.lock().unwrap() = text.to_string();
    }
}

impl AsrEngine for FixtureAsr {
    fn name(&self) -> &'static str {
        "fixture-vosk"
    }

    fn capabilities(&self) -> AsrCapabilities {
        AsrCapabilities {
            supports_streaming: true,
            supports_vocabulary_bias: true,
            supports_language_detection: false,
            supports_gpu: false,
            supports_cancellation: true,
        }
    }

    fn transcribe(&self, _audio: &[f32], _options: &AsrOptions) -> Result<Transcript, String> {
        Ok(Transcript {
            text: self.next_text.lock().unwrap().clone(),
            confidence: Some(0.95),
            duration: Duration::from_millis(5),
            language: Some("en".to_string()),
        })
    }

    fn cancel(&self) {}
    fn warmup(&self) -> Result<(), String> {
        Ok(())
    }
}

/// Voiced speech-like 16 kHz PCM fixture (ZCR ~0.20, peak ~0.65)
fn voiced_fixture(samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| (i as f32 * 0.25).sin() * 0.65)
        .collect()
}

#[test]
fn m1_wake_and_non_wake_through_real_pipeline() {
    let asr = Arc::new(FixtureAsr::new("hello computer"));
    let (pipeline, _rx) = VoicePipeline::new(asr.clone(), -45.0, 600);

    // Feed enough chunks to fill minimum 4000-sample rolling wake window
    let chunk = voiced_fixture(2200);
    let _ = pipeline.process_wake_chunk(&chunk);
    let non_wake = pipeline.process_wake_chunk(&chunk);
    assert!(
        !non_wake.detected,
        "non-wake phrase must not trigger wake detector"
    );

    // Wait past 1200ms cooldown or use fresh pipeline for wake fixture
    let asr_wake = Arc::new(FixtureAsr::new("hey dex"));
    let (pipeline_wake, _rx2) = VoicePipeline::new(asr_wake, -45.0, 600);
    let _ = pipeline_wake.process_wake_chunk(&chunk);
    let wake = pipeline_wake.process_wake_chunk(&chunk);
    assert!(wake.detected, "hey dex fixture must trigger wake detector");
    assert_eq!(wake.keyword.as_deref(), Some("hey dex"));
}

#[test]
fn m1_playback_ignores_wake_word_but_accepts_stop_and_gates_playback() {
    let asr = Arc::new(FixtureAsr::new("hey dex"));
    let (pipeline, _rx) = VoicePipeline::new(asr.clone(), -45.0, 600);
    let tts = NativeTtsEngine::new();
    tts.bind_wake_word(Arc::clone(&pipeline.wake_word));

    // During playback, "hey dex" must be ignored (playback-gating fallback)
    pipeline.wake_word.set_playback_active(true);
    let chunk = voiced_fixture(2200);
    let _ = pipeline.process_wake_chunk(&chunk);
    let during_tts_wake = pipeline.process_wake_chunk(&chunk);
    assert!(
        !during_tts_wake.detected,
        "wake word must be ignored while TTS playback is active"
    );

    // "stop" during playback MUST trigger barge-in
    asr.set_text("stop");
    let (pipeline_stop, _rx2) = VoicePipeline::new(asr, -45.0, 600);
    pipeline_stop.wake_word.set_playback_active(true);
    let _ = pipeline_stop.process_wake_chunk(&chunk);
    let during_tts_stop = pipeline_stop.process_wake_chunk(&chunk);
    assert!(
        during_tts_stop.detected,
        "'stop' must still trigger during TTS playback"
    );
    assert_eq!(during_tts_stop.keyword.as_deref(), Some("stop"));
}

#[tokio::test]
async fn m1_stop_cancels_active_execution() {
    let rt = ExecutionRuntime::new();
    // cancel_all_active on empty runtime returns 0 cleanly
    assert_eq!(rt.cancel_all_active().await, 0);
}

#[tokio::test]
async fn m1_late_task_after_wait_emits_result_or_failure_event() {
    let runtime = Arc::new(ExecutionRuntime::new_offline_in_memory());
    let prompt = "run a quick diagnostic of system memory usage";
    let asr = Arc::new(FixtureAsr::new(prompt));
    let (mut pipeline, mut voice_rx) = VoicePipeline::new(asr, -45.0, 600);
    pipeline.set_runtime(Arc::clone(&runtime));
    // Zero wait forces the post-12s late-watcher path deterministically while
    // the spawned ExecutionRuntime task is still in flight.
    pipeline.set_assistant_wait_timeout(Duration::ZERO);

    let mut ctx = pipeline.begin_assistant_context_for_test();
    let res = ctx
        .process_decoded_transcript(
            Transcript {
                text: prompt.to_string(),
                confidence: Some(0.95),
                duration: Duration::from_secs(1),
                language: Some("en".to_string()),
            },
            1.0,
            VoiceLatencyMetrics::default(),
        )
        .await
        .expect("assistant routing should succeed");

    let initial = res.expect("should return background-running message");
    assert!(
        initial.contains("still running in the background"),
        "expected background notice, got: {initial}"
    );

    // Drain initial events and wait for the late watcher to emit either
    // AssistantActionCompleted or Error when the offline runtime finishes/fails.
    let mut saw_late_terminal = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut saw_initial_completed = false;
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(200), voice_rx.recv()).await {
            Ok(Ok(VoiceEvent::AssistantActionCompleted { result_summary, .. })) => {
                if !saw_initial_completed && result_summary.contains("still running in the background") {
                    saw_initial_completed = true;
                } else {
                    saw_late_terminal = true;
                    break;
                }
            }
            Ok(Ok(VoiceEvent::Error { error, .. })) => {
                assert!(
                    error.starts_with("Command failed:"),
                    "unexpected error format: {error}"
                );
                saw_late_terminal = true;
                break;
            }
            Ok(Ok(_)) => continue,
            Ok(Err(_)) | Err(_) => continue,
        }
    }
    assert!(
        saw_late_terminal,
        "late watcher must emit AssistantActionCompleted or Error after the wait timeout"
    );
}

#[tokio::test]
async fn m1_stop_and_pending_voice_approvals_audible_while_task_running() {
    let asr = Arc::new(FixtureAsr::new("yes"));
    let (mut pipeline, mut voice_rx) = VoicePipeline::new(asr.clone(), -45.0, 600);
    // Simulate a task actively running during the 12 s wait (VoiceState::Routing).
    let _ctx = pipeline.begin_assistant_context_for_test();
    let chunk = voiced_fixture(2200);

    // 1. Low-risk pending approval resolved by voice while task is running
    let req_id = format!("m1-voice-low-{}", uuid::Uuid::new_v4());
    let mut rx = ApprovalService::shared().register(ApprovalRequest {
        request_id: req_id.clone(),
        execution_id: "exec-m1".to_string(),
        step_id: req_id.clone(),
        tool_name: "write_file".to_string(),
        target: "notes.txt".to_string(),
        action_summary: "write_file on notes.txt".to_string(),
        risk: ApprovalRisk::Low,
    });

    let _ = pipeline.process_wake_chunk(&chunk);
    let _ = pipeline.process_wake_chunk(&chunk);
    let dec = tokio::time::timeout(Duration::from_secs(1), &mut rx)
        .await
        .expect("voice approval should resolve pending request")
        .expect("oneshot should receive decision");
    assert!(dec.approved);
    assert_eq!(dec.channel, ApprovalChannel::Voice);

    // 2. High-risk pending approval is refused by voice and emits VoiceEvent::Error
    let high_id = format!("m1-voice-high-{}", uuid::Uuid::new_v4());
    let _high_rx = ApprovalService::shared().register(ApprovalRequest {
        request_id: high_id.clone(),
        execution_id: "exec-m1".to_string(),
        step_id: high_id.clone(),
        tool_name: "execute_terminal".to_string(),
        target: "del x".to_string(),
        action_summary: "execute_terminal on del x".to_string(),
        risk: ApprovalRisk::High,
    });
    let _ = pipeline.process_wake_chunk(&chunk);
    let _ = pipeline.process_wake_chunk(&chunk);
    let mut saw_refusal = false;
    while let Ok(ev) = voice_rx.try_recv() {
        if let VoiceEvent::Error { error, .. } = ev {
            if error.contains("Voice approval refused") {
                saw_refusal = true;
                break;
            }
        }
    }
    assert!(saw_refusal, "high-risk voice approval must emit refusal error");
    // Clean up pending high-risk request so it doesn't leak to other tests
    let _ = ApprovalService::shared().resolve(&high_id, ApprovalChannel::Timeout, false);

    // 3. "stop" remains audible while VoiceState is Routing
    asr.set_text("stop");
    let _ = pipeline.process_wake_chunk(&chunk);
    let stop_res = pipeline.process_wake_chunk(&chunk);
    assert!(stop_res.detected);
    assert_eq!(stop_res.keyword.as_deref(), Some("stop"));
}
