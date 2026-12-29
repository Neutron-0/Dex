//! Unit & Integration Tests for Wake Word Engine and Playback-Gated Echo Suppression

use dex_lib::voice::asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use dex_lib::voice::wakeword::{WakeWordConfig, WakeWordEngine};
use dex_lib::voice::NativeTtsEngine;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct GrammarFixtureAsr {
    text: Mutex<String>,
}

impl GrammarFixtureAsr {
    fn new(text: &str) -> Self {
        Self {
            text: Mutex::new(text.to_string()),
        }
    }

    fn set_text(&self, text: &str) {
        *self.text.lock().unwrap() = text.to_string();
    }
}

impl AsrEngine for GrammarFixtureAsr {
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
            text: self.text.lock().unwrap().clone(),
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

#[test]
fn test_playback_gating_fallback_suppresses_wake_and_allows_stop() {
    let engine = Arc::new(WakeWordEngine::new(WakeWordConfig {
        enabled: true,
        sensitivity: 0.9,
        min_energy_db: -50.0,
        ..Default::default()
    }));
    let tts = NativeTtsEngine::new();
    tts.bind_wake_word(Arc::clone(&engine));

    let asr = GrammarFixtureAsr::new("hey dex");
    let speech_burst: Vec<f32> = (0..4500).map(|i| (i as f32 * 0.25).sin() * 0.65).collect();

    // 1. Playback active: "hey dex" must be suppressed (echo suppression fallback)
    engine.set_playback_active(true);
    let wake_during_tts = engine.process_audio_with_asr(&speech_burst, &asr);
    assert!(
        !wake_during_tts.detected,
        "wake phrase must be suppressed while TTS playback is active"
    );

    // 2. Playback active: "stop" barge-in must still be accepted
    let engine_stop = Arc::new(WakeWordEngine::new(WakeWordConfig {
        enabled: true,
        sensitivity: 0.9,
        min_energy_db: -50.0,
        ..Default::default()
    }));
    tts.bind_wake_word(Arc::clone(&engine_stop));
    engine_stop.set_playback_active(true);
    asr.set_text("stop");
    let stop_during_tts = engine_stop.process_audio_with_asr(&speech_burst, &asr);
    assert!(stop_during_tts.detected);
    assert_eq!(stop_during_tts.keyword.as_deref(), Some("stop"));

    // 3. Playback inactive: "hey dex" works again
    let engine_idle = Arc::new(WakeWordEngine::new(WakeWordConfig {
        enabled: true,
        sensitivity: 0.9,
        min_energy_db: -50.0,
        ..Default::default()
    }));
    engine_idle.set_playback_active(false);
    asr.set_text("hey dex");
    let wake_idle = engine_idle.process_audio_with_asr(&speech_burst, &asr);
    assert!(wake_idle.detected);
    assert_eq!(wake_idle.keyword.as_deref(), Some("hey dex"));
}

#[test]
fn test_wakeword_engine_detection() {
    let engine = WakeWordEngine::new(WakeWordConfig {
        enabled: true,
        sensitivity: 0.9,
        min_energy_db: -50.0,
        ..Default::default()
    });

    assert!(engine.is_enabled());

    // 1. Test silence (should not trigger)
    let silence = vec![0.0f32; 512];
    let res_silence = engine.process_audio_chunk(&silence);
    assert!(!res_silence.detected);

    // 2. Test synthetic voice burst with proper acoustic profile
    let mut speech_burst = Vec::with_capacity(512);
    for i in 0..512 {
        let s = (i as f32 * 0.25).sin() * 0.65;
        speech_burst.push(s);
    }

    let res_speech = engine.process_audio_chunk(&speech_burst);
    assert!(res_speech.confidence > 0.5, "Confidence should recognize voice acoustics: {}", res_speech.confidence);
}
