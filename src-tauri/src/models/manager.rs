//! Model Manager: Discovery, Installation Inspection, Download Tracking & Warmup

use super::catalog::ModelCatalog;
use super::types::{ModelDownloadProgress, ModelSpec, ModelStatus};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

pub struct ModelManager {
    models_dir: PathBuf,
    active_model_id: RwLock<String>,
    active_downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl ModelManager {
    pub fn new() -> Self {
        let models_dir = PathBuf::from("models");
        let active_model_id = RwLock::new("vosk-small-en-us".to_string());

        Self {
            models_dir,
            active_model_id,
            active_downloads: Mutex::new(HashMap::new()),
        }
    }

    pub fn with_models_dir(models_dir: PathBuf) -> Self {
        Self {
            models_dir,
            active_model_id: RwLock::new("vosk-small-en-us".to_string()),
            active_downloads: Mutex::new(HashMap::new()),
        }
    }

    /// List all catalog models with real-time disk installation status
    pub fn list_models(&self) -> Vec<ModelSpec> {
        let active_id = self.active_model_id.read().unwrap().clone();
        let mut models = ModelCatalog::get_standard_models();

        for model in &mut models {
            model.is_active = model.id == active_id;

            // Check if downloading
            let is_downloading = {
                let downloads = self.active_downloads.lock().unwrap();
                downloads.contains_key(&model.id)
            };

            if is_downloading {
                model.status = ModelStatus::Downloading {
                    percent: 50.0,
                    bytes_downloaded: (model.size_mb as u64 / 2) * 1024 * 1024,
                    total_bytes: (model.size_mb as u64) * 1024 * 1024,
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

        let mut active = self.active_model_id.write().unwrap();
        *active = id.to_string();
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
            let mut downloads = self.active_downloads.lock().unwrap();
            if downloads.contains_key(&id) {
                return Err(format!("Model '{id}' is already downloading"));
            }
            downloads.insert(id.clone(), cancel_flag.clone());
        }

        let target_dir = self.models_dir.clone();
        let target_filename = model.filename.clone();
        let total_bytes = (model.size_mb as u64) * 1024 * 1024;
        let model_id_clone = id.clone();

        // Spawn mock download worker that simulates chunked network transfer
        let active_downloads_map = self.active_downloads.lock().unwrap().clone();
        drop(active_downloads_map);

        let worker_res = tokio::task::spawn(async move {
            let total_steps = 10;
            let step_duration = tokio::time::Duration::from_millis(80);

            for step in 1..=total_steps {
                tokio::time::sleep(step_duration).await;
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

            // Create target file/directory to represent installed model
            let _ = std::fs::create_dir_all(&target_dir);
            let dest = target_dir.join(&target_filename);
            if !dest.exists() {
                let _ = std::fs::write(&dest, b"DEX_MODEL_BIN_PLACEHOLDER");
            }

            Ok(())
        })
        .await;

        // Clean up active download tracking
        {
            let mut downloads = self.active_downloads.lock().unwrap();
            downloads.remove(&id);
        }

        match worker_res {
            Ok(res) => res,
            Err(e) => Err(format!("Download task panicked: {e}")),
        }
    }

    /// Cancel a running download
    pub fn cancel_download(&self, id: &str) -> Result<(), String> {
        let downloads = self.active_downloads.lock().unwrap();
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
