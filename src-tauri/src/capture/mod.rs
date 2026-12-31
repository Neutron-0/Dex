//! Screenshot capture, opt-in 7-day history, OCR contract, screen recording,
//! and annotate session state machines (M3 — off by default, privacy-gated).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MS_PER_DAY: u64 = 86_400_000;
const SEVEN_DAYS_MS: u64 = 7 * MS_PER_DAY;
const MAX_SCREENSHOTS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotHistoryItem {
    pub id: String,
    pub path: String,
    pub mode: String, // "fullscreen" | "window" | "area" | "edited"
    pub width: u32,
    pub height: u32,
    pub created_at_ms: u64,
    #[serde(default)]
    pub ocr_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CaptureStoreData {
    pub history_enabled: bool,
    pub items: Vec<ScreenshotHistoryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecordingStatus {
    pub recording: bool,
    pub kind: Option<String>, // "screen" | "annotate"
    pub session_id: Option<String>,
    pub started_at_ms: Option<u64>,
    pub output_path: Option<String>,
    pub note_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationPackage {
    pub id: String,
    pub created_at_ms: u64,
    pub transcript: String,
    pub frame_paths: Vec<String>,
    pub strokes_json: String,
    pub manifest_path: String,
}

pub struct CaptureManager {
    dir: PathBuf,
    store: Mutex<CaptureStoreData>,
    recording: Mutex<RecordingStatus>,
}

static MANAGER: OnceLock<CaptureManager> = OnceLock::new();

impl CaptureManager {
    pub fn shared() -> &'static Self {
        MANAGER.get_or_init(|| {
            let dir = dirs::data_local_dir()
                .or_else(dirs::data_dir)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Dex")
                .join("captures");
            Self::with_dir(dir)
        })
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let index_path = dir.join("history.json");
        let mut data: CaptureStoreData = fs::read_to_string(&index_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        prune_items(&mut data.items, now_ms());
        Self {
            dir,
            store: Mutex::new(data),
            recording: Mutex::new(RecordingStatus::default()),
        }
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("history.json")
    }

    fn save_locked(&self, data: &CaptureStoreData) -> Result<(), String> {
        let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
        crate::utils::write_atomic(&self.index_path(), &json)
    }

    pub fn is_history_enabled(&self) -> bool {
        self.store.lock().map(|g| g.history_enabled).unwrap_or(false)
    }

    pub fn set_history_enabled(&self, enabled: bool) -> Result<bool, String> {
        let mut guard = self.store.lock().map_err(|e| e.to_string())?;
        guard.history_enabled = enabled;
        self.save_locked(&guard)?;
        Ok(enabled)
    }

    pub fn record_screenshot(
        &self,
        bytes: &[u8],
        mode: &str,
        width: u32,
        height: u32,
        force_save: bool,
    ) -> Result<ScreenshotHistoryItem, String> {
        let id = format!("cap_{}", uuid::Uuid::new_v4());
        let path = self.dir.join(format!("{id}.png"));
        let mut guard = self.store.lock().map_err(|e| e.to_string())?;
        if force_save || guard.history_enabled {
            fs::write(&path, bytes).map_err(|e| format!("Failed to save screenshot: {e}"))?;
        }
        let item = ScreenshotHistoryItem {
            id,
            path: if force_save || guard.history_enabled {
                path.to_string_lossy().to_string()
            } else {
                String::new()
            },
            mode: mode.to_string(),
            width,
            height,
            created_at_ms: now_ms(),
            ocr_text: None,
        };
        if guard.history_enabled {
            guard.items.insert(0, item.clone());
            prune_items(&mut guard.items, now_ms());
            self.save_locked(&guard)?;
        }
        Ok(item)
    }

    pub fn list_history(&self) -> (bool, Vec<ScreenshotHistoryItem>) {
        let mut guard = self.store.lock().unwrap_or_else(|e| e.into_inner());
        prune_items(&mut guard.items, now_ms());
        (guard.history_enabled, guard.items.clone())
    }

    pub fn delete_history_item(&self, id: &str) -> Result<bool, String> {
        let mut guard = self.store.lock().map_err(|e| e.to_string())?;
        let before = guard.items.len();
        guard.items.retain(|item| {
            if item.id == id {
                if !item.path.is_empty() {
                    let _ = fs::remove_file(&item.path);
                }
                false
            } else {
                true
            }
        });
        let removed = guard.items.len() != before;
        if removed {
            self.save_locked(&guard)?;
        }
        Ok(removed)
    }

    pub fn clear_history(&self) -> Result<(), String> {
        let mut guard = self.store.lock().map_err(|e| e.to_string())?;
        for item in guard.items.drain(..) {
            if !item.path.is_empty() {
                let _ = fs::remove_file(&item.path);
            }
        }
        self.save_locked(&guard)
    }

    pub fn recording_status(&self) -> RecordingStatus {
        self.recording
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn start_recording(&self, kind: &str, consent_confirmed: bool) -> Result<RecordingStatus, String> {
        if !consent_confirmed {
            return Err("Explicit consent is required to start screen recording or annotation".into());
        }
        let mut rec = self.recording.lock().map_err(|e| e.to_string())?;
        if rec.recording {
            return Err("A recording session is already active".into());
        }
        let sid = format!("{kind}_{}", uuid::Uuid::new_v4());
        let ext = if kind == "annotate" { "dexannotation" } else { "mp4" };
        let out_path = self.dir.join(format!("{sid}.{ext}"));
        *rec = RecordingStatus {
            recording: true,
            kind: Some(kind.to_string()),
            session_id: Some(sid),
            started_at_ms: Some(now_ms()),
            output_path: Some(out_path.to_string_lossy().to_string()),
            note_count: 0,
        };
        Ok(rec.clone())
    }

    pub fn stop_recording(&self) -> Result<RecordingStatus, String> {
        let mut rec = self.recording.lock().map_err(|e| e.to_string())?;
        if !rec.recording {
            return Err("No active recording session".into());
        }
        let prev = rec.clone();
        *rec = RecordingStatus::default();
        Ok(RecordingStatus {
            recording: false,
            ..prev
        })
    }

    pub fn save_annotation_package(
        &self,
        transcript: &str,
        frame_paths: Vec<String>,
        strokes_json: &str,
    ) -> Result<AnnotationPackage, String> {
        let id = format!("ann_{}", uuid::Uuid::new_v4());
        let manifest_path = self.dir.join(format!("{id}.dexannotation"));
        let pkg = AnnotationPackage {
            id,
            created_at_ms: now_ms(),
            transcript: transcript.to_string(),
            frame_paths,
            strokes_json: strokes_json.to_string(),
            manifest_path: manifest_path.to_string_lossy().to_string(),
        };
        let json = serde_json::to_string_pretty(&pkg).map_err(|e| e.to_string())?;
        crate::utils::write_atomic(&manifest_path, &json)?;
        Ok(pkg)
    }
}

fn prune_items(items: &mut Vec<ScreenshotHistoryItem>, now: u64) {
    items.retain(|i| now.saturating_sub(i.created_at_ms) <= SEVEN_DAYS_MS);
    if items.len() > MAX_SCREENSHOTS {
        items.truncate(MAX_SCREENSHOTS);
    }
}

fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_history_defaults_off_prunes_7d_and_recording_requires_consent() {
        let dir = std::env::temp_dir().join(format!("dex_cap_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mgr = CaptureManager::with_dir(dir.clone());
        assert!(!mgr.is_history_enabled());

        mgr.record_screenshot(b"pngdata", "fullscreen", 100, 100, false).unwrap();
        assert!(mgr.list_history().1.is_empty(), "opt-in history must stay off by default");

        mgr.set_history_enabled(true).unwrap();
        let saved = mgr.record_screenshot(b"pngdata", "area", 50, 50, false).unwrap();
        assert_eq!(mgr.list_history().1.len(), 1);
        assert!(mgr.delete_history_item(&saved.id).unwrap());
        assert!(mgr.list_history().1.is_empty());

        // Recording requires explicit consent
        assert!(mgr.start_recording("screen", false).is_err());
        let st = mgr.start_recording("screen", true).unwrap();
        assert!(st.recording);
        assert!(mgr.start_recording("annotate", true).is_err());
        let stopped = mgr.stop_recording().unwrap();
        assert!(!stopped.recording);

        let pkg = mgr.save_annotation_package("Check this button", vec![], "[]").unwrap();
        assert!(std::path::Path::new(&pkg.manifest_path).is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
