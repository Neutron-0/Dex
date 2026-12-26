//! Tauri IPC Command Handlers for Voice & Smart Dictation & Voice Assistant

use crate::voice::events::{DictationMode, VoiceSessionType, VoiceState};
use crate::voice::profile::LanguageProfile;
use crate::voice::VoicePipeline;
use futures_util::FutureExt;
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct VoicePipelineHandle(
    pub Arc<Mutex<VoicePipeline>>,
    pub Arc<std::sync::atomic::AtomicBool>,
    pub Arc<std::sync::Mutex<VoiceState>>,
);

#[tauri::command]
pub async fn start_dictation(
    mode: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<String, String> {
    let dictation_mode = match mode.to_lowercase().as_str() {
        "toggle" => DictationMode::Toggle,
        "continuous" | "hands_free" => DictationMode::Continuous,
        _ => DictationMode::PushToTalk,
    };
    let mut pipeline = voice.0.lock().await;
    pipeline.start_session(dictation_mode, VoiceSessionType::Dictation)
}

#[tauri::command]
pub async fn start_assistant(
    mode: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<String, String> {
    let dictation_mode = match mode.to_lowercase().as_str() {
        "toggle" => DictationMode::Toggle,
        "continuous" | "hands_free" => DictationMode::Continuous,
        _ => DictationMode::PushToTalk,
    };
    let mut pipeline = voice.0.lock().await;
    pipeline.start_session(dictation_mode, VoiceSessionType::Assistant)
}

#[tauri::command]
pub async fn stop_dictation(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<Option<String>, String> {
    stop_inner(&voice.0).await
}

/// Split-phase stop: claim the session under a brief lock, process the
/// utterance with NO pipeline lock held (cancel/status/new sessions stay
/// responsive while ASR/LLM/tools run), then fold counters back briefly.
async fn stop_inner(
    pipeline_arc: &Arc<Mutex<VoicePipeline>>,
) -> Result<Option<String>, String> {
    let mut ctx = {
        let mut pipeline = pipeline_arc.lock().await;
        pipeline.begin_stop()?
    };
    let Some(mut ctx) = ctx.take() else {
        return Ok(None);
    };
    let session_id = ctx.session_id().to_string();
    // Panic isolation: a panic anywhere in processing (ASR glue, router,
    // formatter) must not skip finish_stop and brick the state machine
    // in Transcribing/Routing forever ("already in progress" until
    // restart). Recover with an ownership-checked reset instead.
    let result = match std::panic::AssertUnwindSafe(ctx.process())
        .catch_unwind()
        .await
    {
        Ok(result) => result,
        Err(panic) => {
            let msg = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".to_string());
            let mut pipeline = pipeline_arc.lock().await;
            pipeline.fail_stop_panic(&session_id, format!("Voice processing panicked: {msg}"));
            return Err(format!("Voice processing panicked: {msg}"));
        }
    };
    {
        let mut pipeline = pipeline_arc.lock().await;
        pipeline.finish_stop(ctx);
    }
    result
}

#[tauri::command]
pub async fn cancel_dictation(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    // Fast path through the shared Arcs: the pipeline mutex may be held for
    // the entire stop_session (ASR + LLM + tools), and cancel is precisely
    // the operation that must not queue behind it.
    voice.1.store(true, std::sync::atomic::Ordering::SeqCst);
    {
        let mut state = voice.2.lock().unwrap_or_else(|e| e.into_inner());
        if !matches!(*state, VoiceState::Idle | VoiceState::Cancelled) {
            *state = VoiceState::CancellationRequested;
        }
    }
    // If the mutex is free, do the full synchronous teardown now; if stop
    // processing is in flight it will observe the flag/state above at its
    // next checkpoint and unwind through handle_cancelled.
    if let Ok(mut pipeline) = voice.0.try_lock() {
        pipeline.cancel_session();
    }
    Ok(())
}

#[tauri::command]
pub async fn get_voice_state(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<VoiceState, String> {
    if let Ok(pipeline) = voice.0.try_lock() {
        Ok(pipeline.get_state())
    } else {
        // Contended: answer from the shared state Arc instead of queueing.
        Ok(voice.2.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }
}

#[tauri::command]
pub async fn get_dictionary(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<Vec<String>, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline.dictionary.list_terms())
}

#[tauri::command]
pub async fn add_dictionary_term(
    term: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.dictionary.add_term(&term)
}

#[tauri::command]
pub async fn remove_dictionary_term(
    term: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.dictionary.remove_term(&term)
}

#[tauri::command]
pub async fn get_language_profile(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<LanguageProfile, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline.profile.clone())
}

#[tauri::command]
pub async fn update_language_profile(
    profile: LanguageProfile,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let mut pipeline = voice.0.lock().await;
    let previous = pipeline.profile.clone();
    pipeline.profile = profile.sanitized();
    // Persist; a failed write must not leave RAM claiming a saved preference
    // that the next launch will silently discard.
    if let Err(e) = pipeline.profile.save() {
        pipeline.profile = previous;
        return Err(e);
    }
    Ok(())
}

#[derive(Clone)]
pub struct NativeTtsHandle(pub Arc<crate::voice::NativeTtsEngine>);

#[tauri::command]
pub async fn speak_native_tts(
    text: String,
    voice: Option<String>,
    engine: Option<String>,
    rate: Option<f32>,
    tts: State<'_, NativeTtsHandle>,
) -> Result<(), String> {
    tts.0.speak(&text, voice.as_deref(), engine.as_deref(), rate).await
}

#[tauri::command]
pub async fn tts_status() -> Result<crate::voice::TtsStatus, String> {
    Ok(crate::voice::tts::tts_status())
}

#[tauri::command]
pub async fn stop_native_tts(
    tts: State<'_, NativeTtsHandle>,
) -> Result<(), String> {
    tts.0.stop().await;
    Ok(())
}

#[tauri::command]
pub async fn list_native_voices() -> Result<Vec<crate::voice::NativeVoiceInfo>, String> {
    Ok(crate::voice::NativeTtsEngine::list_installed_voices().await)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct WakeWordStatus {
    pub enabled: bool,
    pub muted: bool,
    pub hotkey: String,
}

#[tauri::command]
pub async fn get_wake_word_status(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<WakeWordStatus, String> {
    let settings = crate::state::settings::load_settings();
    let pipeline = voice.0.lock().await;
    Ok(WakeWordStatus {
        enabled: settings.wake_word_enabled && pipeline.wake_word.is_enabled(),
        muted: pipeline.is_wake_word_muted(),
        hotkey: settings.wake_word_mute_hotkey,
    })
}

#[tauri::command]
pub async fn toggle_wake_word_mute(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<bool, String> {
    let pipeline = voice.0.lock().await;
    let muted = pipeline.toggle_wake_word_mute();
    let mut settings = crate::state::settings::load_settings();
    settings.wake_word_muted = muted;
    let _ = crate::state::settings::save_settings(&settings);
    Ok(muted)
}

#[tauri::command]
pub async fn barge_in_stop(
    voice: State<'_, VoicePipelineHandle>,
    tts: State<'_, NativeTtsHandle>,
) -> Result<(), String> {
    tts.0.stop().await;
    let mut pipeline = voice.0.lock().await;
    pipeline.barge_in_stop();
    Ok(())
}
