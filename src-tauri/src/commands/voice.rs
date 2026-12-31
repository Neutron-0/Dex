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

#[tauri::command]
pub async fn get_parakeet_status(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<crate::voice::asr::ParakeetModelStatus, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline.parakeet.status())
}

#[tauri::command]
pub async fn download_parakeet_model(
    model_id: Option<String>,
    confirmed: bool,
    app: tauri::AppHandle,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<crate::voice::asr::ParakeetModelStatus, String> {
    use tauri::Emitter;
    let id = model_id
        .as_deref()
        .map(crate::voice::asr::ParakeetModelId::from_str_lenient)
        .unwrap_or(crate::voice::asr::ParakeetModelId::ParakeetUnifiedEn);
    if !confirmed {
        let spec = id.spec();
        return Err(format!(
            "Download requires confirmation ({}, {} MB, license {})",
            spec.display_name,
            spec.bytes / (1024 * 1024),
            spec.license
        ));
    }
    let emit_app = app.clone();
    crate::voice::asr::parakeet::download_parakeet_model_with_progress(id, move |prog| {
        let _ = emit_app.emit("download:progress", &prog);
    })
    .await?;
    let pipeline = voice.0.lock().await;
    pipeline.parakeet.set_model(id);
    Ok(pipeline.parakeet.status())
}

#[tauri::command]
pub async fn cancel_parakeet_download() -> Result<(), String> {
    crate::voice::asr::parakeet::cancel_parakeet_download();
    Ok(())
}

#[tauri::command]
pub async fn unload_parakeet_model(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.parakeet.unload();
    Ok(())
}

#[tauri::command]
pub async fn get_cleanup_model_status(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<crate::voice::cleanup::CleanupModelStatus, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline.cleanup.status())
}

#[tauri::command]
pub async fn download_cleanup_model(
    confirmed: bool,
    app: tauri::AppHandle,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<crate::voice::cleanup::CleanupModelStatus, String> {
    use tauri::Emitter;
    if !confirmed {
        return Err(format!(
            "Download requires confirmation ({} MB, license {})",
            crate::voice::cleanup::CLEANUP_V3_BYTES / (1024 * 1024),
            crate::voice::cleanup::CLEANUP_V3_LICENSE
        ));
    }
    let emit_app = app.clone();
    crate::voice::cleanup::download_cleanup_model_with_progress(move |prog| {
        let _ = emit_app.emit("download:progress", &prog);
    })
    .await?;
    let pipeline = voice.0.lock().await;
    Ok(pipeline.cleanup.status())
}

#[tauri::command]
pub async fn cancel_cleanup_download() -> Result<(), String> {
    crate::voice::cleanup::cancel_cleanup_download();
    Ok(())
}

#[tauri::command]
pub async fn list_dictation_replacements(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<std::collections::HashMap<String, String>, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline.dictionary.get_replacements())
}

#[tauri::command]
pub async fn add_dictation_replacement(
    from: String,
    to: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.dictionary.add_replacement(&from, &to)
}

#[tauri::command]
pub async fn remove_dictation_replacement(
    from: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.dictionary.remove_replacement(&from)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AudioInputDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[tauri::command]
pub async fn list_audio_input_devices() -> Result<Vec<AudioInputDeviceInfo>, String> {
    tokio::task::spawn_blocking(|| {
        use cpal::traits::{DeviceTrait, HostTrait};
        let host = cpal::default_host();
        let default_name = host.default_input_device().and_then(|d| d.name().ok());
        let mut out = Vec::new();
        if let Ok(devices) = host.input_devices() {
            for dev in devices {
                if let Ok(name) = dev.name() {
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    out.push(AudioInputDeviceInfo { name, is_default });
                }
            }
        }
        out
    })
    .await
    .map_err(|e| format!("Audio device enumeration failed: {e}"))
}

#[tauri::command]
pub async fn list_speech_models() -> Result<Vec<crate::voice::asr::catalog::SpeechModelEntry>, String> {
    Ok(crate::voice::asr::catalog::list_speech_models())
}

#[tauri::command]
pub async fn import_custom_asr_model(
    path: String,
    display_name: Option<String>,
) -> Result<crate::voice::asr::catalog::SpeechModelEntry, String> {
    crate::voice::asr::catalog::import_custom_asr_model(
        std::path::Path::new(&path),
        display_name.as_deref(),
    )
}

#[tauri::command]
pub async fn switch_speech_model(
    model_id: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<String, String> {
    let mut settings = crate::state::settings::load_settings();
    settings.parakeet_model = model_id.clone();
    crate::state::settings::save_settings(&settings)?;
    if matches!(model_id.as_str(), "parakeet_unified_en" | "parakeet_v3") {
        let pipeline = voice.0.lock().await;
        pipeline
            .parakeet
            .set_model(crate::voice::asr::ParakeetModelId::from_str_lenient(&model_id));
    }
    Ok(model_id)
}

#[tauri::command]
pub async fn get_output_pipeline() -> Result<crate::voice::output_pipeline::OutputPipelineConfig, String> {
    Ok(crate::voice::output_pipeline::load_config())
}

#[tauri::command]
pub async fn save_output_pipeline(
    config: crate::voice::output_pipeline::OutputPipelineConfig,
) -> Result<(), String> {
    for step in &config.default_steps {
        crate::voice::output_pipeline::OutputPipelineConfig::validate_step_safety(step)?;
    }
    for steps in config.app_overrides.values() {
        for step in steps {
            crate::voice::output_pipeline::OutputPipelineConfig::validate_step_safety(step)?;
        }
    }
    crate::voice::output_pipeline::save_config(&config)
}

#[tauri::command]
pub async fn paste_last_dictation(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<String, String> {
    let pipeline = voice.0.lock().await;
    pipeline.paste_last_dictation()
}

#[tauri::command]
pub async fn search_dictation_history(
    query: Option<String>,
    limit: Option<usize>,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<Vec<crate::voice::history::DictationHistoryEntry>, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline
        .history
        .search(query.as_deref().unwrap_or(""), limit.unwrap_or(100)))
}

#[tauri::command]
pub async fn clear_dictation_history(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.history.clear()
}

#[tauri::command]
pub async fn set_dictation_history_retention(
    retention: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<crate::voice::history::HistoryRetention, String> {
    let ret = crate::voice::history::HistoryRetention::from_str_lenient(&retention);
    let pipeline = voice.0.lock().await;
    pipeline.history.set_retention(ret)?;
    Ok(ret)
}

#[tauri::command]
pub async fn list_dictation_snippets(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<std::collections::HashMap<String, String>, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline.dictionary.list_snippets())
}

#[tauri::command]
pub async fn add_dictation_snippet(
    cue: String,
    expansion: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.dictionary.add_snippet(&cue, &expansion)
}

#[tauri::command]
pub async fn remove_dictation_snippet(
    cue: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let pipeline = voice.0.lock().await;
    pipeline.dictionary.remove_snippet(&cue)
}
