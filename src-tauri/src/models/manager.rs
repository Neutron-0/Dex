//! Model Manager: Discovery, Installation Inspection, Download Tracking & Warmup

use super::catalog::ModelCatalog;
use super::types::{ModelDownloadProgress, ModelSpec, ModelStatus};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// (percent, bytes_downloaded, total_bytes) per in-flight model download.
type DownloadProgressMap = Arc<Mutex<HashMap<String, (f32, u64, u64)>>>;

/// Hard download-size cap derived from the catalog's expected size:
/// twice the catalog size plus 64 MiB of slack (servers occasionally
/// serve a different build than catalogued), with a 512 MiB floor for
/// catalog entries without a usable size.
fn download_size_cap(catalog_bytes: u64) -> u64 {
    const FLOOR: u64 = 512 * 1024 * 1024;
    const SLACK: u64 = 64 * 1024 * 1024;
    catalog_bytes
        .saturating_mul(2)
        .saturating_add(SLACK)
        .max(FLOOR)
}

/// SHA-256 (hex) of a file, streamed. Blocking IO — callers use
/// spawn_blocking or accept the cost on the download-finalize path.
fn sha256_of_file_blocking(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f =
        std::fs::File::open(path).map_err(|e| format!("Failed to open downloaded file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 256 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("Failed to read downloaded file: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest.iter() {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok(hex)
}

/// Trust-on-first-use checksum pinning for model downloads. The catalog
/// carries no hashes, so the first successful download's SHA-256 is pinned
/// in the DB (`model_sha256:<id>`); every later download of the same model
/// must reproduce it or the install is refused. This detects endpoint
/// compromise/content substitution after first install (HTTPS + size cap
/// cover the first download). If the DB is unavailable the pin cannot be
/// read or stored: log and proceed rather than brick downloads (the pin
/// is defense-in-depth, not the only control).
fn verify_or_pin_model_sha256(model_id: &str, hex: &str) -> Result<(), String> {
    let key = format!("model_sha256:{model_id}");
    let db = match crate::storage::Database::open_default() {
        Ok(db) => db,
        Err(e) => {
            log::warn!(target: "models", "checksum pinning unavailable (DB open failed: {e}); proceeding without pin for {model_id}");
            return Ok(());
        }
    };
    match db.get_kv(&key) {
        Some(pin) if pin != hex => Err(format!(
            "Downloaded model '{model_id}' checksum mismatch (pinned {pin}, got {hex}); refusing to install"
        )),
        Some(_) => Ok(()),
        None => {
            if let Err(e) = db.set_kv(&key, hex) {
                log::warn!(target: "models", "failed to pin model checksum for {model_id}: {e}");
            }
            Ok(())
        }
    }
}

/// Remove the files created by a failed extraction attempt plus the
/// downloaded archive itself.
fn cleanup_extracted(created_files: &[PathBuf], temp_dest: &Path) {
    for p in created_files {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(temp_dest);
}

/// Extract a downloaded zip archive with a hard cap on the total
/// extracted size (a zip bomb must not fill the disk). Blocking file I/O
/// by design: callers run it on the blocking pool.
///
/// On failure every file created by this attempt is removed again, so a
/// half-extracted model never looks "Installed".
fn extract_zip_bounded(
    temp_dest: &Path,
    final_dest: &Path,
    extract_cap: u64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    use std::io::Read;

    let zip_file =
        std::fs::File::open(temp_dest).map_err(|e| format!("Failed to open downloaded zip: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(zip_file).map_err(|e| format!("Invalid zip archive: {e}"))?;
    std::fs::create_dir_all(final_dest).map_err(|e| e.to_string())?;

    let mut extracted_total: u64 = 0;
    let mut created_files: Vec<PathBuf> = Vec::new();

    for i in 0..archive.len() {
        if cancel.load(Ordering::Relaxed) {
            cleanup_extracted(&created_files, temp_dest);
            return Err("Download cancelled by user".to_string());
        }
        let mut entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(e) => {
                cleanup_extracted(&created_files, temp_dest);
                return Err(format!("Zip extraction failed: {e}"));
            }
        };
        // `enclosed_name` rejects absolute paths and `..` traversal.
        let outpath = match entry.enclosed_name() {
            Some(p) => final_dest.join(p),
            None => continue,
        };

        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&outpath);
            continue;
        }
        if entry.size() > extract_cap.saturating_sub(extracted_total) {
            cleanup_extracted(&created_files, temp_dest);
            return Err(format!(
                "Zip entry '{}' would exceed extraction cap ({extract_cap} bytes)",
                entry.name()
            ));
        }
        if let Some(p) = outpath.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let mut outfile = match std::fs::File::create(&outpath) {
            Ok(f) => f,
            Err(e) => {
                cleanup_extracted(&created_files, temp_dest);
                return Err(format!("Zip extraction failed: {e}"));
            }
        };
        // Copy through a bounded reader as a second guard in case the
        // header size understates the real entry.
        let remaining = extract_cap - extracted_total;
        let mut limited = entry.by_ref().take(remaining + 1);
        match std::io::copy(&mut limited, &mut outfile) {
            Ok(written) => {
                if written > remaining {
                    drop(outfile);
                    created_files.push(outpath);
                    cleanup_extracted(&created_files, temp_dest);
                    return Err(format!("Zip extraction exceeded cap ({extract_cap} bytes)"));
                }
                extracted_total += written;
                created_files.push(outpath);
            }
            Err(e) => {
                drop(outfile);
                cleanup_extracted(&created_files, temp_dest);
                return Err(format!("Zip extraction failed: {e}"));
            }
        }
    }

    let _ = std::fs::remove_file(temp_dest);

    // Auto-flatten if the archive contained an enclosing root folder.
    if !final_dest.join("am").exists() {
        if let Ok(entries) = std::fs::read_dir(final_dest) {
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
    Ok(())
}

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

        // Persist first: a swallowed write would show the model as active
        // in this session and silently revert to the old one after a
        // restart. An unavailable database is a failed activation, not a
        // session-only one.
        let db = crate::storage::Database::open_default()
            .map_err(|e| format!("Failed to persist the active model: {e}"))?;
        db.set_kv("active_model_id", id)
            .map_err(|e| format!("Failed to persist the active model: {e}"))?;

        {
            let mut active = self.active_model_id.write().unwrap_or_else(|e| e.into_inner());
            *active = id.to_string();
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
                Ok(format!("Model '{}' successfully warmed up — verified present on disk ({:.1} MB; not loaded into memory)", model.name, size_bytes as f64 / (1024.0 * 1024.0)))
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
            let _ = tokio::fs::create_dir_all(&target_dir).await;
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
                let _ = tokio::fs::write(&final_dest, b"MOCK_MODEL_BIN_DATA").await;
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
            use tokio::io::AsyncWriteExt;

            // Hard size cap from the catalog's expected size: a compromised
            // or wrong endpoint must not fill the disk. Legitimate servers
            // may serve a somewhat different size than the catalog claims,
            // hence the generous multiplier + slack.
            let size_cap = download_size_cap(total_bytes);

            let mut file = tokio::fs::File::create(&temp_dest)
                .await
                .map_err(|e| format!("Failed to create temp download file: {e}"))?;
            let mut downloaded: u64 = 0;

            while let Some(chunk_res) = stream.next().await {
                if cancel_flag.load(Ordering::Relaxed) {
                    let _ = tokio::fs::remove_file(&temp_dest).await;
                    return Err("Download cancelled by user".to_string());
                }

                let chunk = chunk_res.map_err(|e| format!("Network chunk read error: {e}"))?;
                downloaded += chunk.len() as u64;
                if downloaded > size_cap {
                    drop(file);
                    let _ = tokio::fs::remove_file(&temp_dest).await;
                    return Err(format!(
                        "Download exceeded size cap ({size_cap} bytes for catalog size {total_bytes} bytes); aborting"
                    ));
                }
                file.write_all(&chunk)
                    .await
                    .map_err(|e| format!("File write error: {e}"))?;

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

            file.flush().await.map_err(|e| format!("File flush error: {e}"))?;
            drop(file);

            // Zip extraction is heavy blocking file I/O (hundreds of MiB
            // and thousands of entries): run it on the blocking pool so it
            // cannot stall the async workers that serve IPC.
            if download_url.ends_with(".zip") {
                // Extract into a staging dir first and swap into place only
                // on full success: extraction previously wrote straight
                // into the live model dir (File::create truncation), so a
                // mid-extraction failure destroyed the working model.
                let staging_dir = target_dir.join(format!(
                    ".staging-{}-{}",
                    target_filename,
                    &uuid::Uuid::new_v4().simple().to_string()[..12]
                ));
                let backup_dir = target_dir.join(format!(
                    ".backup-{}-{}",
                    target_filename,
                    &uuid::Uuid::new_v4().simple().to_string()[..12]
                ));
                let temp_for_extract = temp_dest.clone();
                let staging_for_extract = staging_dir.clone();
                let backup_for_swap = backup_dir.clone();
                let final_for_swap = final_dest.clone();
                let cancel_for_extract = cancel_flag.clone();
                let model_id_for_hash = model_id_clone.clone();
                let extract_cap = size_cap.saturating_mul(8);
                tokio::task::spawn_blocking(move || -> Result<(), String> {
                    // Integrity gate BEFORE extraction: pin/verify the
                    // archive checksum so a substituted archive never
                    // reaches the model directory.
                    let zip_hex = sha256_of_file_blocking(&temp_for_extract)?;
                    if let Err(e) = verify_or_pin_model_sha256(&model_id_for_hash, &zip_hex) {
                        let _ = std::fs::remove_file(&temp_for_extract);
                        return Err(e);
                    }
                    if let Err(e) = extract_zip_bounded(
                        &temp_for_extract,
                        &staging_for_extract,
                        extract_cap,
                        &cancel_for_extract,
                    ) {
                        let _ = std::fs::remove_dir_all(&staging_for_extract);
                        return Err(e);
                    }
                    // Swap: live -> backup, staging -> live, drop backup.
                    // Any failure restores the backup so the previously
                    // installed model survives a failed re-download.
                    if final_for_swap.exists() {
                        std::fs::rename(&final_for_swap, &backup_for_swap).map_err(|e| {
                            let _ = std::fs::remove_dir_all(&staging_for_extract);
                            format!("Failed to set aside existing model: {e}")
                        })?;
                    }
                    if let Err(e) = std::fs::rename(&staging_for_extract, &final_for_swap) {
                        if backup_for_swap.exists() {
                            let _ = std::fs::rename(&backup_for_swap, &final_for_swap);
                        }
                        let _ = std::fs::remove_dir_all(&staging_for_extract);
                        return Err(format!("Failed to install extracted model: {e}"));
                    }
                    if backup_for_swap.exists() {
                        let _ = std::fs::remove_dir_all(&backup_for_swap);
                    }
                    Ok(())
                })
                .await
                .map_err(|e| format!("Zip extraction worker failed: {e}"))??;
                let _ = tokio::fs::remove_file(&temp_dest).await;
            } else {
                // Integrity gate before install: pin/verify the SHA-256
                // of the downloaded bytes (TOFU — see
                // verify_or_pin_model_sha256). A mismatch refuses the
                // install and leaves the previous model untouched.
                let temp_clone = temp_dest.clone();
                let hex = tokio::task::spawn_blocking(move || sha256_of_file_blocking(&temp_clone))
                    .await
                    .map_err(|e| format!("Checksum worker failed: {e}"))??;
                if let Err(e) = verify_or_pin_model_sha256(&model_id_clone, &hex) {
                    let _ = tokio::fs::remove_file(&temp_dest).await;
                    return Err(e);
                }
                // Swap via backup: move the live file aside, rename the
                // verified download in, then drop the backup. A rename
                // failure restores the previous model instead of leaving
                // the path empty. Failures propagate (previously ignored:
                // caller got Ok while a stale file remained and showed
                // "Installed").
                let backup_dest = target_dir.join(format!("{}.bak", target_filename));
                let had_existing = final_dest.exists();
                if had_existing {
                    tokio::fs::rename(&final_dest, &backup_dest)
                        .await
                        .map_err(|e| format!("Failed to set aside existing model file: {e}"))?;
                }
                match tokio::fs::rename(&temp_dest, &final_dest).await {
                    Ok(()) => {
                        if had_existing {
                            let _ = tokio::fs::remove_file(&backup_dest).await;
                        }
                    }
                    Err(e) => {
                        if had_existing {
                            let _ = tokio::fs::rename(&backup_dest, &final_dest).await;
                        }
                        return Err(format!("Failed to finalize model file: {e}"));
                    }
                }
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
        fn go(
            path: &Path,
            visited: &mut std::collections::HashSet<std::path::PathBuf>,
            depth: usize,
        ) -> u64 {
            if depth > 32 {
                return 0;
            }
            if path.is_file() {
                return std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            }
            if path.is_dir() {
                // A symlink cycle (models/link -> models) would otherwise
                // recurse until stack overflow.
                let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
                if !visited.insert(canon) {
                    return 0;
                }
                let mut total = 0;
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        total += go(&entry.path(), visited, depth + 1);
                    }
                }
                return total;
            }
            0
        }
        go(
            path,
            &mut std::collections::HashSet::new(),
            0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).expect("create zip file");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, options).expect("start zip entry");
            zip.write_all(data).expect("write zip entry");
        }
        zip.finish().expect("finish zip");
    }

    #[test]
    fn sha256_of_file_matches_known_vector() {
        let dir = std::env::temp_dir().join(format!("dex_sha_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let f = dir.join("abc.bin");
        std::fs::write(&f, b"abc").expect("write fixture");
        assert_eq!(
            sha256_of_file_blocking(&f).expect("hash must succeed"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_zip_bounded_writes_entries_and_enforces_cap() {
        let dir = std::env::temp_dir().join(format!("dex_zip_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let cancel = AtomicBool::new(false);

        let zip_path = dir.join("model.zip");
        write_zip(&zip_path, &[("am/model.bin", b"payload")]);
        let out = dir.join("out");
        extract_zip_bounded(&zip_path, &out, 1024, &cancel).expect("extraction must succeed");
        assert_eq!(
            std::fs::read(out.join("am").join("model.bin")).expect("extracted file"),
            b"payload"
        );

        // A zip bomb (entry larger than the cap) is rejected and leaves no
        // half-extracted file behind.
        let big_zip = dir.join("big.zip");
        write_zip(&big_zip, &[("am/big.bin", &vec![0u8; 4096][..])]);
        let out2 = dir.join("out2");
        let err = extract_zip_bounded(&big_zip, &out2, 128, &cancel)
            .expect_err("oversized entry must be rejected");
        assert!(err.contains("cap"), "unexpected error: {err}");
        assert!(!out2.join("am").join("big.bin").exists());

        // A cancelled download stops the extraction and cleans up.
        let zip3 = dir.join("cancel.zip");
        write_zip(&zip3, &[("am/one.bin", b"data")]);
        let out3 = dir.join("out3");
        let cancelled = AtomicBool::new(true);
        let err = extract_zip_bounded(&zip3, &out3, 1024, &cancelled)
            .expect_err("cancelled extraction must fail");
        assert!(err.contains("cancelled"), "unexpected error: {err}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_cap_scales_with_catalog_size() {
        // Unknown catalog size → floor.
        assert_eq!(download_size_cap(0), 512 * 1024 * 1024);
        // 40 MiB model → 2*40 + 64 = 144 MiB, floored to 512 MiB.
        assert_eq!(download_size_cap(40 * 1024 * 1024), 512 * 1024 * 1024);
        // 1 GiB model → 2 GiB + 64 MiB, no floor interference.
        assert_eq!(
            download_size_cap(1024 * 1024 * 1024),
            2 * 1024 * 1024 * 1024 + 64 * 1024 * 1024
        );
        // Saturating arithmetic: absurd catalog sizes cannot wrap.
        assert_eq!(download_size_cap(u64::MAX), u64::MAX);
    }
}
