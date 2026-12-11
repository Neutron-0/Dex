//! Unit and Integration Tests for Phase 2 Voice Foundation Subsystem

use dex_lib::voice::asr::benchmark::run_benchmark;
use dex_lib::voice::asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use dex_lib::voice::capture::StreamResampler;
use dex_lib::voice::events::{VoiceEvent, VoiceState};
use dex_lib::voice::metrics::VoiceLatencyMetrics;
use dex_lib::voice::vad::{db_to_level, frame_db, SilenceDetector, FRAME_SAMPLES, SAMPLE_RATE};
use dex_lib::voice::VoicePipeline;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Mock ASR Engine for deterministic testing
struct MockAsrEngine {
    cancellable: bool,
    cancelled: Arc<AtomicBool>,
    response_text: String,
}

impl MockAsrEngine {
    fn new(response_text: &str) -> Self {
        Self {
            cancellable: true,
            cancelled: Arc::new(AtomicBool::new(false)),
            response_text: response_text.to_string(),
        }
    }
}

impl AsrEngine for MockAsrEngine {
    fn name(&self) -> &'static str {
        "mock_asr"
    }

    fn capabilities(&self) -> AsrCapabilities {
        AsrCapabilities {
            supports_streaming: true,
            supports_vocabulary_bias: true,
            supports_language_detection: true,
            supports_gpu: false,
            supports_cancellation: self.cancellable,
        }
    }

    fn warmup(&self) -> Result<(), String> {
        Ok(())
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    fn transcribe(&self, _audio: &[f32], _options: &AsrOptions) -> Result<Transcript, String> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Err("Cancelled".to_string());
        }
        Ok(Transcript {
            text: self.response_text.clone(),
            confidence: Some(0.98),
            duration: Duration::from_millis(50),
            language: Some("en".to_string()),
        })
    }
}

#[test]
fn test_vad_frame_db_and_levels() {
    let silence = vec![0.0f32; FRAME_SAMPLES];
    let db = frame_db(&silence);
    assert_eq!(db, -100.0);

    let level_silence = db_to_level(db, -60.0, 0.0);
    assert_eq!(level_silence, 0.0);

    let full_scale = vec![1.0f32; FRAME_SAMPLES];
    let db_full = frame_db(&full_scale);
    assert!((db_full - 0.0).abs() < 0.01);

    let level_full = db_to_level(db_full, -60.0, 0.0);
    assert_eq!(level_full, 1.0);
}

#[test]
fn test_stream_resampler_identity() {
    let mut resampler = StreamResampler::new(16000, 16000);
    let input = vec![0.1f32, 0.2, 0.3, 0.4];
    let mut out = Vec::new();
    resampler.process(&input, &mut out);
    assert_eq!(out.len(), input.len());
}

#[test]
fn test_stream_resampler_48k_to_16k() {
    let mut resampler = StreamResampler::new(48000, 16000);
    // 12 input samples at 48kHz -> 4 output samples at 16kHz
    let input = vec![0.0f32, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0];
    let mut out = Vec::new();
    resampler.process(&input, &mut out);
    assert_eq!(out.len(), 4);
}

#[test]
fn test_silence_detector_transitions() {
    let mut detector = SilenceDetector::new(-45.0, 300);
    assert!(!detector.speech_detected());

    // 1. Digital silence: no speech
    let silence_frame = vec![0.0f32; FRAME_SAMPLES];
    assert!(!detector.feed(&silence_frame));
    assert!(!detector.speech_detected());

    // 2. Speech frame (1kHz sine)
    let speech_frame: Vec<f32> = (0..FRAME_SAMPLES)
        .map(|i| 0.8 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / SAMPLE_RATE as f32).sin())
        .collect();
    assert!(!detector.feed(&speech_frame));
    assert!(detector.speech_detected());

    // 3. Hangover silence (exceeding 300ms = 10 frames of 30ms)
    let mut done = false;
    for _ in 0..12 {
        if detector.feed(&silence_frame) {
            done = true;
            break;
        }
    }
    assert!(done, "Silence detector should have latched after hangover");
}

#[test]
fn test_mock_asr_benchmark() {
    let engine = MockAsrEngine::new("Hello world from Dex");
    let bench = run_benchmark(&engine);
    assert!(bench.supported);
    assert_eq!(bench.engine_name, "mock_asr");
    assert!(bench.error.is_none());
}

#[test]
fn test_voice_event_serialization() {
    let metrics = VoiceLatencyMetrics {
        capture_finalization_ms: 10,
        vad_ms: 5,
        queue_wait_ms: 2,
        asr_ms: 120,
        formatting_ms: 1,
        injection_ms: 15,
        total_latency_ms: 153,
    };

    let event = VoiceEvent::DictationInserted {
        session_id: "test-session-123".to_string(),
        inserted_text: "Hello from Dex dictation".to_string(),
        method: "paste_with_restore".to_string(),
        metrics,
    };

    let json = serde_json::to_string(&event).expect("Serialization failed");
    assert!(json.contains("test-session-123"));
    assert!(json.contains("Hello from Dex dictation"));
}

#[tokio::test]
async fn test_voice_pipeline_state_and_cancel() {
    let mock_asr = Arc::new(MockAsrEngine::new("Testing cancellation"));
    let (mut pipeline, _rx) = VoicePipeline::new(mock_asr, -45.0, 500);

    assert_eq!(pipeline.get_state(), VoiceState::Idle);

    // Test session cancellation when idle
    pipeline.cancel_session();
    assert_eq!(pipeline.get_state(), VoiceState::Idle);
}

/// Hardware-dependent: constructs a real VoicePipeline and starts an actual
/// audio capture session. On machines/runners without an audio input device
/// WASAPI init can hard-crash the process (access violation in the audio
/// worker), so this is opt-in locally: `cargo test --test voice_tests -- --ignored`.
#[test]
#[ignore = "requires a real audio input device (WASAPI); crashes headless CI runners"]
fn test_continuous_listening_dictation_mode() {
    use dex_lib::voice::asr::vosk::VoskEngine;
    use dex_lib::voice::events::{DictationMode, VoiceSessionType};
    use std::path::PathBuf;

    let asr = Arc::new(VoskEngine::new(PathBuf::from("models/mock-model")));
    let (mut pipeline, _rx) = VoicePipeline::new(asr, -45.0, 600);

    let session_id = pipeline.start_session(DictationMode::Continuous, VoiceSessionType::Dictation);
    assert!(session_id.is_ok());

    let state = pipeline.get_state();
    assert_eq!(state, dex_lib::voice::events::VoiceState::Listening);

    pipeline.cancel_session();
}
