//! Meetings & audio/video file transcription store (M4 — off by default, consent-gated).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub speaker: String, // "You" | "Them"
    pub start_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingRecord {
    pub id: String,
    pub title: String,
    pub created_at_ms: u64,
    pub duration_ms: u64,
    pub segments: Vec<TranscriptSegment>,
    pub notes: String,
    #[serde(default)]
    pub source_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MeetingRecorderStatus {
    pub recording: bool,
    pub meeting_id: Option<String>,
    pub title: Option<String>,
    pub started_at_ms: Option<u64>,
    pub consent_confirmed: bool,
}

pub struct MeetingsManager {
    dir: PathBuf,
    records: Mutex<Vec<MeetingRecord>>,
    recorder: Mutex<MeetingRecorderStatus>,
}

static MANAGER: OnceLock<MeetingsManager> = OnceLock::new();

impl MeetingsManager {
    pub fn shared() -> &'static Self {
        MANAGER.get_or_init(|| {
            let dir = dirs::data_local_dir()
                .or_else(dirs::data_dir)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Dex")
                .join("meetings");
            Self::with_dir(dir)
        })
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let index = dir.join("meetings.json");
        let records = fs::read_to_string(&index)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<MeetingRecord>>(&s).ok())
            .unwrap_or_default();
        Self {
            dir,
            records: Mutex::new(records),
            recorder: Mutex::new(MeetingRecorderStatus::default()),
        }
    }

    fn save_locked(&self, items: &[MeetingRecord]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
        crate::utils::write_atomic(&self.dir.join("meetings.json"), &json)
    }

    pub fn status(&self) -> MeetingRecorderStatus {
        self.recorder
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn start_recording(&self, title: &str, consent_confirmed: bool) -> Result<MeetingRecorderStatus, String> {
        if !consent_confirmed {
            return Err("Meeting recording requires explicit participant consent confirmation".into());
        }
        let mut st = self.recorder.lock().map_err(|e| e.to_string())?;
        if st.recording {
            return Err("A meeting recording is already in progress".into());
        }
        let id = format!("mtg_{}", uuid::Uuid::new_v4());
        *st = MeetingRecorderStatus {
            recording: true,
            meeting_id: Some(id),
            title: Some(if title.trim().is_empty() { "Untitled Meeting".into() } else { title.trim().to_string() }),
            started_at_ms: Some(now_ms()),
            consent_confirmed: true,
        };
        Ok(st.clone())
    }

    pub fn stop_recording(&self) -> Result<MeetingRecord, String> {
        let mut st = self.recorder.lock().map_err(|e| e.to_string())?;
        if !st.recording {
            return Err("No meeting recording is currently active".into());
        }
        let started = st.started_at_ms.unwrap_or_else(now_ms);
        let record = MeetingRecord {
            id: st.meeting_id.clone().unwrap_or_else(|| format!("mtg_{}", uuid::Uuid::new_v4())),
            title: st.title.clone().unwrap_or_else(|| "Untitled Meeting".into()),
            created_at_ms: started,
            duration_ms: now_ms().saturating_sub(started),
            segments: Vec::new(),
            notes: String::new(),
            source_file: None,
        };
        *st = MeetingRecorderStatus::default();
        drop(st);

        let mut list = self.records.lock().map_err(|e| e.to_string())?;
        list.insert(0, record.clone());
        self.save_locked(&list)?;
        Ok(record)
    }

    pub fn upsert_record(&self, record: MeetingRecord) -> Result<MeetingRecord, String> {
        let mut list = self.records.lock().map_err(|e| e.to_string())?;
        list.retain(|m| m.id != record.id);
        list.insert(0, record.clone());
        self.save_locked(&list)?;
        Ok(record)
    }

    pub fn list(&self) -> Vec<MeetingRecord> {
        self.records.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get(&self, id: &str) -> Option<MeetingRecord> {
        self.records
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|m| m.id == id)
            .cloned()
    }

    pub fn search(&self, query: &str) -> Vec<MeetingRecord> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.list();
        }
        self.records
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|m| {
                m.title.to_ascii_lowercase().contains(&q)
                    || m.notes.to_ascii_lowercase().contains(&q)
                    || m.segments.iter().any(|s| s.text.to_ascii_lowercase().contains(&q))
            })
            .cloned()
            .collect()
    }

    pub fn delete(&self, id: &str) -> Result<bool, String> {
        let mut list = self.records.lock().map_err(|e| e.to_string())?;
        let before = list.len();
        list.retain(|m| m.id != id);
        let removed = list.len() != before;
        if removed {
            self.save_locked(&list)?;
        }
        Ok(removed)
    }

    pub fn update_notes(&self, id: &str, notes: &str) -> Result<MeetingRecord, String> {
        let mut list = self.records.lock().map_err(|e| e.to_string())?;
        let item = list
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or_else(|| format!("Meeting '{id}' not found"))?;
        item.notes = notes.to_string();
        let out = item.clone();
        self.save_locked(&list)?;
        Ok(out)
    }
}

/// Supported media extensions for local file transcription.
pub const SUPPORTED_MEDIA_EXTENSIONS: &[&str] = &["wav", "mp3", "flac", "ogg", "m4a", "mp4"];

pub fn is_supported_media_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| SUPPORTED_MEDIA_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Decode a standard PCM16 mono/stereo RIFF WAV file into f32 samples ([-1.0, 1.0]).
pub fn decode_wav_pcm16(path: &Path) -> Result<(u32, Vec<f32>), String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read WAV file: {e}"))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid RIFF/WAVE header".into());
    }
    let channels = u16::from_le_bytes([bytes[22], bytes[23]]) as usize;
    let sample_rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let bits_per_sample = u16::from_le_bytes([bytes[34], bytes[35]]);
    if channels == 0 || bits_per_sample != 16 {
        return Err("Only PCM 16-bit WAV files are supported by the built-in decoder".into());
    }
    let mut idx = 12usize;
    while idx + 8 <= bytes.len() {
        let chunk_id = &bytes[idx..idx + 4];
        let chunk_size = u32::from_le_bytes([bytes[idx + 4], bytes[idx + 5], bytes[idx + 6], bytes[idx + 7]]) as usize;
        idx += 8;
        if chunk_id == b"data" {
            let end = (idx + chunk_size).min(bytes.len());
            let data = &bytes[idx..end];
            let frame_bytes = channels * 2;
            let mut mono = Vec::with_capacity(data.len() / frame_bytes);
            for frame in data.chunks_exact(frame_bytes) {
                let mut sum = 0.0f32;
                for ch in 0..channels {
                    let s = i16::from_le_bytes([frame[ch * 2], frame[ch * 2 + 1]]) as f32 / 32768.0;
                    sum += s;
                }
                mono.push(sum / channels as f32);
            }
            return Ok((sample_rate, mono));
        }
        idx = idx.saturating_add(chunk_size);
    }
    Err("WAV file missing 'data' chunk".into())
}

fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_wav_pcm16(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + data_len as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn meeting_consent_search_and_wav_fixture_decode() {
        let dir = std::env::temp_dir().join(format!("dex_mtg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mgr = MeetingsManager::with_dir(dir.clone());

        assert!(mgr.start_recording("Standup", false).is_err());
        let st = mgr.start_recording("Standup", true).unwrap();
        assert!(st.recording);
        let mut rec = mgr.stop_recording().unwrap();
        rec.segments.push(TranscriptSegment {
            speaker: "You".into(),
            start_ms: 0,
            text: "Let us ship the Windows installer".into(),
        });
        mgr.upsert_record(rec.clone()).unwrap();
        assert_eq!(mgr.search("installer").len(), 1);
        assert!(mgr.search("nonexistent").is_empty());

        mgr.update_notes(&rec.id, "Decided to ship Friday").unwrap();
        assert!(mgr.get(&rec.id).unwrap().notes.contains("Friday"));

        let wav = dir.join("fixture.wav");
        fs::write(&wav, make_wav_pcm16(16000, &[0, 16384, -16384, 0])).unwrap();
        assert!(is_supported_media_file(&wav));
        let (sr, samples) = decode_wav_pcm16(&wav).unwrap();
        assert_eq!(sr, 16000);
        assert_eq!(samples.len(), 4);
        assert!(samples[1] > 0.49 && samples[1] < 0.51);
        let _ = fs::remove_dir_all(&dir);
    }
}
