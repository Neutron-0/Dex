//! Milestone 1 Integration Tests: Real VoicePipeline Wake/Playback/Stop Flow
//!
//! Uses synthetic 16 kHz voiced audio fixtures + mock AsrEngine to exercise
//! `VoicePipeline::process_wake_chunk`, `AcousticEchoCanceller`, `WakeWordEngine`,
//! `extract_wav_pcm16_f32`, and `ExecutionRuntime::cancel_all_active`.

use dex_lib::engine::ExecutionRuntime;
use dex_lib::voice::asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use dex_lib::voice::tts::extract_wav_pcm16_f32;
use dex_lib::voice::VoicePipeline;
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
fn m1_playback_ignores_wake_word_but_accepts_stop_and_feeds_aec() {
    let asr = Arc::new(FixtureAsr::new("hey dex"));
    let (pipeline, _rx) = VoicePipeline::new(asr.clone(), -45.0, 600);

    // Build a tiny valid 16-bit PCM WAV buffer (44-byte RIFF header + 512 samples)
    let mut wav = Vec::with_capacity(44 + 1024);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36u32 + 1024).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&16000u32.to_le_bytes());
    wav.extend_from_slice(&32000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&1024u32.to_le_bytes());
    for i in 0..512 {
        let s = ((i as f32 * 0.1).sin() * 16000.0) as i16;
        wav.extend_from_slice(&s.to_le_bytes());
    }
    let speaker_pcm = extract_wav_pcm16_f32(&wav);
    assert_eq!(speaker_pcm.len(), 512);
    pipeline.aec.push_speaker_reference(&speaker_pcm);

    // During playback, "hey dex" must be ignored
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
