use crate::voice::events::{DictationMode, VoiceState};
use crate::voice::VoicePipeline;
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct VoicePipelineHandle(pub Arc<Mutex<VoicePipeline>>);

#[tauri::command]
pub async fn start_dictation(
    mode: String,
    voice: State<'_, VoicePipelineHandle>,
) -> Result<String, String> {
    let dictation_mode = match mode.to_lowercase().as_str() {
        "toggle" => DictationMode::Toggle,
        _ => DictationMode::PushToTalk,
    };
    let mut pipeline = voice.0.lock().await;
    pipeline.start_session(dictation_mode)
}

#[tauri::command]
pub async fn stop_dictation(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<Option<String>, String> {
    let mut pipeline = voice.0.lock().await;
    pipeline.stop_session().await
}

#[tauri::command]
pub async fn cancel_dictation(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<(), String> {
    let mut pipeline = voice.0.lock().await;
    pipeline.cancel_session();
    Ok(())
}

#[tauri::command]
pub async fn get_voice_state(
    voice: State<'_, VoicePipelineHandle>,
) -> Result<VoiceState, String> {
    let pipeline = voice.0.lock().await;
    Ok(pipeline.get_state())
}
