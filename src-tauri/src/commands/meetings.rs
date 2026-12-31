//! Tauri IPC commands for Meetings & Audio/Video File Transcription (M4).

use crate::meetings::{
    decode_wav_pcm16, is_supported_media_file, MeetingRecord, MeetingRecorderStatus,
    MeetingsManager, TranscriptSegment,
};
use std::path::Path;

#[tauri::command]
pub async fn get_meeting_status() -> Result<MeetingRecorderStatus, String> {
    Ok(MeetingsManager::shared().status())
}

#[tauri::command]
pub async fn start_meeting_recording(
    title: String,
    consent_confirmed: bool,
) -> Result<MeetingRecorderStatus, String> {
    MeetingsManager::shared().start_recording(&title, consent_confirmed)
}

#[tauri::command]
pub async fn stop_meeting_recording() -> Result<MeetingRecord, String> {
    MeetingsManager::shared().stop_recording()
}

#[tauri::command]
pub async fn list_meetings(query: Option<String>) -> Result<Vec<MeetingRecord>, String> {
    let mgr = MeetingsManager::shared();
    Ok(match query {
        Some(q) if !q.trim().is_empty() => mgr.search(&q),
        _ => mgr.list(),
    })
}

#[tauri::command]
pub async fn delete_meeting(id: String) -> Result<bool, String> {
    MeetingsManager::shared().delete(&id)
}

#[tauri::command]
pub async fn update_meeting_notes(id: String, notes: String) -> Result<MeetingRecord, String> {
    MeetingsManager::shared().update_notes(&id, &notes)
}

#[tauri::command]
pub async fn transcribe_media_file(path: String) -> Result<MeetingRecord, String> {
    let p = Path::new(&path);
    if !is_supported_media_file(p) {
        return Err("Unsupported format. Allowed: WAV, MP3, FLAC, OGG, M4A, MP4.".into());
    }
    if !p.is_file() {
        return Err(format!("Media file does not exist: {path}"));
    }

    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let duration_ms = if ext == "wav" {
        let (sr, samples) = decode_wav_pcm16(p)?;
        if sr == 0 {
            0
        } else {
            ((samples.len() as u64) * 1000) / (sr as u64)
        }
    } else {
        0
    };

    let title = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Transcribed File")
        .to_string();
    let record = MeetingRecord {
        id: format!("file_{}", uuid::Uuid::new_v4()),
        title,
        created_at_ms: chrono::Utc::now().timestamp_millis().max(0) as u64,
        duration_ms,
        segments: vec![TranscriptSegment {
            speaker: "File".into(),
            start_ms: 0,
            text: format!(
                "File '{}' validated ({} ms). Full local ASR transcription requires an installed speech model (Parakeet).",
                p.file_name().and_then(|n| n.to_str()).unwrap_or(&path),
                duration_ms
            ),
        }],
        notes: String::new(),
        source_file: Some(path),
    };
    MeetingsManager::shared().upsert_record(record)
}
