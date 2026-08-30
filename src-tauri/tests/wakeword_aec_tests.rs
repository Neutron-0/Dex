//! Unit & Integration Tests for Acoustic Echo Cancellation (AEC) and Wake Word Engine

use dex_lib::voice::aec::{AcousticEchoCanceller, AecConfig};
use dex_lib::voice::conversational::{ConversationalSessionManager, ConversationalState};
use dex_lib::voice::wakeword::{WakeWordConfig, WakeWordEngine};

#[test]
fn test_aec_subtraction_and_filter() {
    let aec = AcousticEchoCanceller::new(AecConfig::default());

    // 1. Generate synthetic speaker playback audio (sine wave)
    let speaker_samples: Vec<f32> = (0..512)
        .map(|i| (i as f32 * 0.1).sin() * 0.5)
        .collect();

    // 2. Feed speaker audio to reference ring buffer
    aec.push_speaker_reference(&speaker_samples);

    // 3. Generate microphone audio containing speaker echo + low voice
    let mic_samples: Vec<f32> = speaker_samples.iter().map(|&s| s * 0.8 + 0.05).collect();

    // 4. Process through AEC
    let clean = aec.process_microphone_chunk(&mic_samples);
    assert_eq!(clean.len(), mic_samples.len());

    // Clean audio should have lower energy than the echo-polluted mic signal
    let mic_energy: f32 = mic_samples.iter().map(|s| s * s).sum();
    let clean_energy: f32 = clean.iter().map(|s| s * s).sum();
    assert!(clean_energy <= mic_energy, "AEC should suppress speaker echo energy");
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

#[test]
fn test_conversational_barge_in_interruption() {
    let session = ConversationalSessionManager::new(5);
    assert_eq!(session.get_state(), ConversationalState::Idle);

    // 1. Assistant starts speaking
    session.set_state(ConversationalState::SpeakingResponse);
    assert_eq!(session.get_state(), ConversationalState::SpeakingResponse);

    // 2. User starts speaking during response -> should trigger barge-in
    let interrupted = session.handle_user_speech_start();
    assert!(interrupted, "Should detect barge-in and interrupt speech");
    assert_eq!(session.get_state(), ConversationalState::ActiveListening);
}

#[test]
fn test_conversational_follow_up_timeout() {
    let session = ConversationalSessionManager::new(0); // 0s timeout for instant expiry
    session.complete_response();
    assert_eq!(session.get_state(), ConversationalState::ListeningForFollowUp);

    std::thread::sleep(std::time::Duration::from_millis(50));
    let expired = session.check_timeout();
    assert!(expired);
    assert_eq!(session.get_state(), ConversationalState::Idle);
}
