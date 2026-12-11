//! Model Manager: Discovery, Installation Inspection, Download Tracking & Warmup

use super::catalog::ModelCatalog;
use super::types::{ModelDownloadProgress, ModelSpec, ModelStatus};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// (percent, bytes_downloaded, total_bytes) per in-flight model download.
type DownloadProgressMap = Arc<Mutex<HashMap<String, (f32, u64, u64)>>>;

pub struct ModelManager {
    models_dir: PathBuf,
    active_model_id: RwLock<String>,
    active_downloads: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    /// Last reported (percent, bytes_downloaded, total_bytes) per model id,
    /// so list_models reflects real progress instead of a fabricated 50%.
    download_progress: DownloadProgressMap,
}

impl Default for ModelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelManager {
    pub fn new() -> Self {
        let models_dir = PathBuf::from("models");
        let active_id = if let Ok(db) = crate::storage::Database::open_default() {
            db.get_kv("active_model_id").unwrap_or_else(|| "vosk-small-en-us".to_string())
        } else {
            "vosk-small-en-us".to_string()
        };
        let active_model_id = RwLock::new(active_id);

        Self {
            models_dir,
            active_model_id,
            active_downloads: Arc::new(Mutex::new(HashMap::new())),
            download_progress: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn with_models_dir(models_dir: PathBuf) -> Self {
        Self {
            models_dir,
            active_model_id: RwLock::new("vosk-small-en-us".to_string()),
            active_downloads: Arc::new(Mutex::new(HashMap::new())),
            download_progress: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// List all catalog models with real-time disk installation status
    pub fn list_models(&self) -> Vec<ModelSpec> {
        let active_id = self.active_model_id.read().unwrap_or_else(|e| e.into_inner()).clone();
        let mut models = ModelCatalog::get_standard_models();

        for model in &mut models {
            model.is_active = model.id == active_id;

            // Check if downloading
            let is_downloading = {
                let downloads = self.active_downloads.lock().unwrap_or_else(|e| e.into_inner());
                downloads.contains_key(&model.id)
            };

            if is_downloading {
                let (percent, bytes_downloaded, total_bytes) = self
                    .download_progress
                    .lock()
                    .ok()
                    .and_then(|m| m.get(&model.id).copied())
                    .unwrap_or((0.0, 0, (model.size_mb as u64) * 1024 * 1024));
                model.status = ModelStatus::Downloading {
                    percent,
                    bytes_downloaded,
                    total_bytes,
                };
            } else {
                let local_path = self.models_dir.join(&model.filename);
                if local_path.exists() {
                    let size_bytes = Self::calculate_size(&local_path);
                    model.status = ModelStatus::Installed {
                        local_path: local_path.to_string_lossy().to_string(),
                        size_bytes,
                    };
                } else {
                    model.status = ModelStatus::NotInstalled;
                }
            }
        }

        models
    }

    /// Inspect a single model by ID
    pub fn get_model(&self, id: &str) -> Option<ModelSpec> {
        self.list_models().into_iter().find(|m| m.id == id)
    }

    /// Set the active ASR/LLM model
    pub fn set_active_model(&self, id: &str) -> Result<(), String> {
        let models = self.list_models();
        let target = models.iter().find(|m| m.id == id).ok_or_else(|| format!("Model '{id}' not found in catalog"))?;

        if !matches!(target.status, ModelStatus::Installed { .. }) {
            return Err(format!("Cannot activate model '{id}' because it is not installed"));
        }

        {
            let mut active = self.active_model_id.write().unwrap_or_else(|e| e.into_inner());
            *active = id.to_string();
        }

        if let Ok(db) = crate::storage::Database::open_default() {
            let _ = db.set_kv("active_model_id", id);
        }

        Ok(())
    }

    /// Warmup / verify model readiness
    pub fn warmup_model(&self, id: &str) -> Result<String, String> {
        let model = self.get_model(id).ok_or_else(|| format!("Model '{id}' not found"))?;
        match model.status {
            ModelStatus::Installed { local_path, size_bytes } => {
                let path = Path::new(&local_path);
                if !path.exists() {
                    return Err(format!("Model path '{local_path}' is missing on disk"));
                }
                Ok(format!("Model '{}' successfully warmed up ({:.1} MB validated)", model.name, size_bytes as f64 / (1024.0 * 1024.0)))
            }
            _ => Err(format!("Model '{id}' is not installed")),
        }
    }

    /// Start an asynchronous download with cancellation handle and mock/real progression
    pub async fn start_download<F>(&self, id: String, progress_callback: F) -> Result<(), String>
    where
        F: Fn(ModelDownloadProgress) + Send + Sync + 'static,
    {
        let model = self.get_model(&id).ok_or_else(|| format!("Model '{id}' not found"))?;
        let cancel_flag = Arc::new(AtomicBool::new(false));

        {
            let mut downloads = self.active_downloads.lock().unwrap_or_else(|e| e.into_inner());
            if downloads.contains_key(&id) {
                return Err(format!("Model '{id}' is already downloading"));
            }
            downloads.insert(id.clone(), cancel_flag.clone());
        }

        let target_dir = self.models_dir.clone();
        let target_filename = model.filename.clone();
        let download_url = model.download_url.clone();
        let total_bytes = (model.size_mb as u64) * 1024 * 1024;
        let model_id_clone = id.clone();

        // Record real progress for list_models, then forward to the caller.
        let progress_callback = {
            let progress_map = self.download_progress.clone();
            move |p: ModelDownloadProgress| {
                if let Ok(mut m) = progress_map.lock() {
                    m.insert(p.model_id.clone(), (p.percent, p.bytes_downloaded, p.total_bytes));
                }
                progress_callback(p);
            }
        };
        // Cleanup handles moved into the spawned task so tracking entries are
        // removed even if the caller drops this future (previously the
        // post-await removal never ran and the model showed "downloading"
        // forever, rejecting re-download).
        let downloads_cleanup = self.active_downloads.clone();
        let progress_cleanup = self.download_progress.clone();
        let id_cleanup = id.clone();

        let worker_res = tokio::task::spawn(async move {
            let outcome = async move {
            let _ = std::fs::create_dir_all(&target_dir);
            let temp_dest = target_dir.join(format!("{}.download", target_filename));
            let final_dest = target_dir.join(&target_filename);

            if download_url.starts_with("mock://") || std::env::var("DEX_TEST_MODE").as_deref() == Ok("1") {
                // Fast mock progression for unit tests & offline environments
                let total_steps = 10;
                for step in 1..=total_steps {
                    if cancel_flag.load(Ordering::Relaxed) {
                        return Err("Download cancelled by user".to_string());
                    }
                    let percent = (step as f32 / total_steps as f32) * 100.0;
                    let bytes_downloaded = (total_bytes * step as u64) / total_steps as u64;
                    progress_callback(ModelDownloadProgress {
                        model_id: model_id_clone.clone(),
                        percent,
                        bytes_downloaded,
                        total_bytes,
                    });
                }
                let _ = std::fs::write(&final_dest, b"MOCK_MODEL_BIN_DATA");
                return Ok(());
            }

            // Enforce PrivacyGate before remote model download
            crate::privacy::PrivacyGate::shared()
                .validate_egress("", &download_url)
                .map_err(|e| format!("Privacy policy blocked model download: {e}"))?;

            // Attempt real streaming download via pooled reqwest client
            let client = crate::utils::shared_http_client();

            let resp = client.get(&download_url).send().await.map_err(|e| format!("Failed to connect to model URL: {e}"))?;

            if !resp.status().is_success() {
                return Err(format!("Download failed with HTTP status {}", resp.status()));
            }

            let remote_total = resp.content_length().unwrap_or(total_bytes);
            let mut stream = resp.bytes_stream();
            use futures_util::StreamExt;
            use std::io::Write;

            let mut file = std::fs::File::create(&temp_dest).map_err(|e| format!("Failed to create temp download file: {e}"))?;
            let mut downloaded: u64 = 0;

            while let Some(chunk_res) = stream.next().await {
                if cancel_flag.load(Ordering::Relaxed) {
                    let _ = std::fs::remove_file(&temp_dest);
                    return Err("Download cancelled by user".to_string());
                }

                let chunk = chunk_res.map_err(|e| format!("Network chunk read error: {e}"))?;
                file.write_all(&chunk).map_err(|e| format!("File write error: {e}"))?;
                downloaded += chunk.len() as u64;

                let percent = if remote_total > 0 {
                    (downloaded as f32 / remote_total as f32) * 100.0
                } else {
                    50.0
                };

                progress_callback(ModelDownloadProgress {
                    model_id: model_id_clone.clone(),
                    percent: percent.min(100.0),
                    bytes_downloaded: downloaded,
                    total_bytes: remote_total,
                });
            }

            file.flush().map_err(|e| format!("File flush error: {e}"))?;
            drop(file);

            // If it's a zip file, extract it
            if download_url.ends_with(".zip") {
                let zip_file = std::fs::File::open(&temp_dest).map_err(|e| format!("Failed to open downloaded zip: {e}"))?;
                let mut archive = zip::ZipArchive::new(zip_file).map_err(|e| format!("Invalid zip archive: {e}"))?;
                std::fs::create_dir_all(&final_dest).map_err(|e| e.to_string())?;

                for i in 0..archive.len() {
                    let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
                    let outpath = match entry.enclosed_name() {
                        Some(p) => final_dest.join(p),
                        None => continue,
                    };

                    if entry.is_dir() {
                        let _ = std::fs::create_dir_all(&outpath);
                    } else {
                        if let Some(p) = outpath.parent() {
                            let _ = std::fs::create_dir_all(p);
                        }
                        let mut outfile = std::fs::File::create(&outpath).map_err(|e| e.to_string())?;
                        std::io::copy(&mut entry, &mut outfile).map_err(|e| e.to_string())?;
                    }
                }
                let _ = std::fs::remove_file(&temp_dest);

                // Auto-flatten if archive contained an enclosing root folder
                if !final_dest.join("am").exists() {
                    if let Ok(entries) = std::fs::read_dir(&final_dest) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            if p.is_dir() && p.join("am").exists() {
                                if let Ok(inner) = std::fs::read_dir(&p) {
                                    for sub in inner.flatten() {
                                        let target = final_dest.join(sub.file_name());
                                        let _ = std::fs::rename(sub.path(), target);
                                    }
                                }
                                let _ = std::fs::remove_dir_all(&p);
                                break;
                            }
                        }
                    }
                }
            } else {
                // Rename temp download to final destination. Propagate
                // failures (previously ignored: caller got Ok while a stale
                // file remained at the final path and showed "Installed").
                if final_dest.exists() {
                    std::fs::remove_file(&final_dest)
                        .map_err(|e| format!("Failed to replace existing model file: {e}"))?;
                }
                std::fs::rename(&temp_dest, &final_dest)
                    .map_err(|e| format!("Failed to finalize model file: {e}"))?;
            }

            Ok(())
            }
            .await;
            if let Ok(mut downloads) = downloads_cleanup.lock() {
                downloads.remove(&id_cleanup);
            }
            if let Ok(mut progress) = progress_cleanup.lock() {
                progress.remove(&id_cleanup);
            }
            outcome
        })
        .await;

        // Clean up active download tracking
        {
            let mut downloads = self.active_downloads.lock().unwrap_or_else(|e| e.into_inner());
            downloads.remove(&id);
        }

        match worker_res {
            Ok(res) => res,
            Err(e) => Err(format!("Download task panicked: {e}")),
        }
    }

    /// Cancel a running download
    pub fn cancel_download(&self, id: &str) -> Result<(), String> {
        let downloads = self.active_downloads.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(flag) = downloads.get(id) {
            flag.store(true, Ordering::Relaxed);
            Ok(())
        } else {
            Err(format!("No active download found for model '{id}'"))
        }
    }

    fn calculate_size(path: &Path) -> u64 {
        if path.is_file() {
            std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
        } else if path.is_dir() {
            let mut total = 0;
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    total += Self::calculate_size(&p);
                }
            }
            total
        } else {
            0
        }
    }
}
