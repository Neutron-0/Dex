//! Local Parakeet Speech Recognition via `transcribe.cpp` (Vulkan + CPU fallback)
//!
//! Vosk stays dedicated to low-CPU wake-word / "stop" spotting; Parakeet
//! (`parakeet-unified-en-0.6b-Q8_0.gguf` or `parakeet-tdt-0.6b-v3-Q8_0.gguf`)
//! powers high-accuracy local dictation and command transcription.

use super::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ParakeetModelId {
    #[default]
    ParakeetUnifiedEn,
    ParakeetV3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParakeetModelSpec {
    pub id: ParakeetModelId,
    pub display_name: &'static str,
    pub filename: &'static str,
    pub repository: &'static str,
    pub revision: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    pub license: &'static str,
}

pub const PARAKEET_UNIFIED_EN: ParakeetModelSpec = ParakeetModelSpec {
    id: ParakeetModelId::ParakeetUnifiedEn,
    display_name: "Parakeet Unified English (0.6B Q8_0)",
    filename: "parakeet-unified-en-0.6b-Q8_0.gguf",
    repository: "handy-computer/parakeet-unified-en-0.6b-gguf",
    revision: "7e948f21b7bdbac698d3318db9d350f1096f3b6c",
    bytes: 731_357_568,
    sha256: "4b50b6dd862bf6e346929aaf4f5eaacec003bfa3f56462d6c874b41ef2f38795",
    license: "CC-BY-4.0",
};

pub const PARAKEET_V3: ParakeetModelSpec = ParakeetModelSpec {
    id: ParakeetModelId::ParakeetV3,
    display_name: "Parakeet v3 Multilingual (0.6B Q8_0)",
    filename: "parakeet-tdt-0.6b-v3-Q8_0.gguf",
    repository: "handy-computer/parakeet-tdt-0.6b-v3-gguf",
    revision: "85ac09ea12fc4b1112fa76810059364bc6adc9de",
    bytes: 739_508_576,
    sha256: "5859f77944efcd8eafa23a6350731960b2b55b2203df51f319665c807d802cc7",
    license: "CC-BY-4.0",
};

impl ParakeetModelId {
    pub fn spec(self) -> &'static ParakeetModelSpec {
        match self {
            Self::ParakeetUnifiedEn => &PARAKEET_UNIFIED_EN,
            Self::ParakeetV3 => &PARAKEET_V3,
        }
    }

    pub fn from_str_lenient(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "parakeet_v3" | "v3" => Self::ParakeetV3,
            _ => Self::ParakeetUnifiedEn,
        }
    }
}

impl ParakeetModelSpec {
    pub fn download_url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repository, self.revision, self.filename
        )
    }
}

pub fn models_dir() -> PathBuf {
    dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Dex")
        .join("models")
        .join("asr")
}

pub fn model_path_for(id: ParakeetModelId) -> PathBuf {
    models_dir().join(id.spec().filename)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParakeetModelStatus {
    pub id: ParakeetModelId,
    pub display_name: String,
    pub installed: bool,
    pub path: String,
    pub bytes: u64,
    pub size_mb: u64,
    pub sha256: String,
    pub license: String,
    pub download_url: String,
    pub loaded: bool,
    pub active_backend: String,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
struct WarmParakeet {
    model: transcribe_cpp::Model,
    backend_label: String,
    last_used: Instant,
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
struct WarmParakeet {
    backend_label: String,
    last_used: Instant,
}

pub struct ParakeetEngine {
    model_id: Mutex<ParakeetModelId>,
    custom_path: Mutex<Option<PathBuf>>,
    warm: Arc<Mutex<Option<WarmParakeet>>>,
    idle_unload_secs: Mutex<Option<u64>>,
    cancel_requested: Arc<AtomicBool>,
    vocabulary: Arc<Mutex<Vec<String>>>,
}

impl Default for ParakeetEngine {
    fn default() -> Self {
        Self::new(ParakeetModelId::ParakeetUnifiedEn)
    }
}

impl ParakeetEngine {
    pub fn new(model_id: ParakeetModelId) -> Self {
        Self {
            model_id: Mutex::new(model_id),
            custom_path: Mutex::new(None),
            warm: Arc::new(Mutex::new(None)),
            idle_unload_secs: Mutex::new(None),
            cancel_requested: Arc::new(AtomicBool::new(false)),
            vocabulary: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn with_path(model_id: ParakeetModelId, path: PathBuf) -> Self {
        let engine = Self::new(model_id);
        *engine.custom_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
        engine
    }

    pub fn set_vocabulary(&self, terms: Vec<String>) {
        *self.vocabulary.lock().unwrap_or_else(|e| e.into_inner()) = terms;
    }

    pub fn set_idle_unload_secs(&self, secs: Option<u64>) {
        *self.idle_unload_secs.lock().unwrap_or_else(|e| e.into_inner()) = secs.filter(|&s| s > 0);
    }

    pub fn set_model(&self, model_id: ParakeetModelId) {
        let mut id_guard = self.model_id.lock().unwrap_or_else(|e| e.into_inner());
        if *id_guard != model_id {
            *id_guard = model_id;
            *self.warm.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }

    pub fn resolved_path(&self) -> PathBuf {
        if let Some(ref p) = *self.custom_path.lock().unwrap_or_else(|e| e.into_inner()) {
            return p.clone();
        }
        let id = *self.model_id.lock().unwrap_or_else(|e| e.into_inner());
        model_path_for(id)
    }

    pub fn is_installed(&self) -> bool {
        let path = self.resolved_path();
        if !path.is_file() {
            return false;
        }
        let id = *self.model_id.lock().unwrap_or_else(|e| e.into_inner());
        if self.custom_path.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            return fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false);
        }
        fs::metadata(&path).map(|m| m.len() == id.spec().bytes).unwrap_or(false)
    }

    pub fn is_loaded(&self) -> bool {
        self.warm.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn unload(&self) {
        *self.warm.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Unload the warm model if `idle_unload_secs` is configured and exceeded.
    pub fn maybe_unload_if_idle(&self) -> bool {
        let limit = *self.idle_unload_secs.lock().unwrap_or_else(|e| e.into_inner());
        let Some(secs) = limit else {
            return false;
        };
        let mut warm = self.warm.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref w) = *warm {
            if w.last_used.elapsed() >= Duration::from_secs(secs) {
                *warm = None;
                return true;
            }
        }
        false
    }

    pub fn status(&self) -> ParakeetModelStatus {
        let id = *self.model_id.lock().unwrap_or_else(|e| e.into_inner());
        let spec = id.spec();
        let path = self.resolved_path();
        let installed = self.is_installed();
        let (loaded, active_backend) = {
            let warm = self.warm.lock().unwrap_or_else(|e| e.into_inner());
            match &*warm {
                Some(w) => (true, w.backend_label.clone()),
                None => (false, "unloaded".to_string()),
            }
        };
        ParakeetModelStatus {
            id,
            display_name: spec.display_name.to_string(),
            installed,
            path: path.display().to_string(),
            bytes: spec.bytes,
            size_mb: spec.bytes / (1024 * 1024),
            sha256: spec.sha256.to_string(),
            license: spec.license.to_string(),
            download_url: spec.download_url(),
            loaded,
            active_backend,
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    fn ensure_loaded(&self) -> Result<(), String> {
        {
            let mut warm = self.warm.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref mut w) = *warm {
                w.last_used = Instant::now();
                return Ok(());
            }
        }
        let path = self.resolved_path();
        if !path.is_file() {
            return Err(format!(
                "Parakeet model not downloaded at {}. Confirm download in Settings > Voice first.",
                path.display()
            ));
        }
        let path_str = path.to_string_lossy().to_string();
        // Try Vulkan GPU first, then fall back cleanly to CPU.
        let (model, backend_label) = match transcribe_cpp::Model::load_with(
            &path_str,
            &transcribe_cpp::ModelOptions {
                backend: transcribe_cpp::Backend::Vulkan,
                ..Default::default()
            },
        ) {
            Ok(m) => (m, "vulkan".to_string()),
            Err(vk_err) => {
                log::warn!(
                    target: "voice",
                    "Parakeet Vulkan load failed ({vk_err}); falling back to CPU"
                );
                let cpu_model = transcribe_cpp::Model::load_with(
                    &path_str,
                    &transcribe_cpp::ModelOptions {
                        backend: transcribe_cpp::Backend::Cpu,
                        ..Default::default()
                    },
                )
                .map_err(|cpu_err| {
                    format!("Parakeet load failed (vulkan: {vk_err}; cpu: {cpu_err})")
                })?;
                (cpu_model, "cpu".to_string())
            }
        };

        let mut warm = self.warm.lock().unwrap_or_else(|e| e.into_inner());
        *warm = Some(WarmParakeet {
            model,
            backend_label,
            last_used: Instant::now(),
        });
        Ok(())
    }

    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    fn ensure_loaded(&self) -> Result<(), String> {
        Err("Parakeet transcribe.cpp is configured for Windows x86_64".to_string())
    }
}

impl AsrEngine for ParakeetEngine {
    fn name(&self) -> &'static str {
        "parakeet"
    }

    fn capabilities(&self) -> AsrCapabilities {
        AsrCapabilities {
            supports_streaming: false,
            supports_vocabulary_bias: true,
            supports_language_detection: true,
            supports_gpu: true,
            supports_cancellation: true,
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String> {
        if audio.is_empty() {
            return Ok(Transcript {
                text: String::new(),
                confidence: None,
                duration: Duration::ZERO,
                language: None,
            });
        }
        self.cancel_requested.store(false, Ordering::SeqCst);
        self.ensure_loaded()?;

        let vocab = self.vocabulary.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut run_opts = transcribe_cpp::RunOptions::default();
        if let Some(ref lang) = options.language {
            if !lang.trim().is_empty() && lang != "auto" {
                run_opts.language = Some(lang.clone());
            }
        }
        if !vocab.is_empty() {
            run_opts.vocabulary = vocab;
        }

        let start = Instant::now();
        let result = {
            let mut warm = self.warm.lock().unwrap_or_else(|e| e.into_inner());
            let w = warm
                .as_mut()
                .ok_or_else(|| "Parakeet model unloaded unexpectedly".to_string())?;
            w.last_used = Instant::now();
            let mut session = w
                .model
                .session()
                .map_err(|e| format!("Parakeet session failed: {e}"))?;
            session
                .run(audio, &run_opts)
                .map_err(|e| format!("Parakeet transcription failed: {e}"))?
        };

        if self.cancel_requested.load(Ordering::SeqCst) {
            return Err("Parakeet transcription cancelled".to_string());
        }

        Ok(Transcript {
            text: result.text.trim().to_string(),
            confidence: None,
            duration: start.elapsed(),
            language: result.language,
        })
    }

    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    fn transcribe(&self, _audio: &[f32], _options: &AsrOptions) -> Result<Transcript, String> {
        Err("Parakeet transcribe.cpp is configured for Windows x86_64".to_string())
    }

    fn cancel(&self) {
        self.cancel_requested.store(true, Ordering::SeqCst);
    }

    fn warmup(&self) -> Result<(), String> {
        self.ensure_loaded()
    }
}

/// Download and SHA-256 verify a pinned Parakeet model into `%LOCALAPPDATA%/Dex/models/asr/`.
/// Call only after explicit user confirmation showing the download size.
pub async fn download_parakeet_model(id: ParakeetModelId) -> Result<PathBuf, String> {
    let spec = id.spec();
    let dir = models_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create models dir: {e}"))?;
    let target = dir.join(spec.filename);
    if target.is_file()
        && fs::metadata(&target).map(|m| m.len()).unwrap_or(0) == spec.bytes
        && verify_sha256(&target, spec.sha256)?
    {
        return Ok(target);
    }

    let partial = dir.join(format!("{}.partial", spec.filename));
    let url = spec.download_url();
    let client = reqwest::Client::builder()
        .user_agent("Dex/0.3.0")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Download request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let mut file = File::create(&partial)
        .map_err(|e| format!("Failed to create partial file {}: {e}", partial.display()))?;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Download stream error: {e}"))?
    {
        file.write_all(&chunk)
            .map_err(|e| format!("Write error: {e}"))?;
    }
    file.flush().map_err(|e| format!("Flush error: {e}"))?;
    drop(file);

    let len = fs::metadata(&partial)
        .map_err(|e| format!("Stat error: {e}"))?
        .len();
    if len != spec.bytes {
        let _ = fs::remove_file(&partial);
        return Err(format!(
            "Downloaded size mismatch: got {len} bytes, expected {}",
            spec.bytes
        ));
    }
    if !verify_sha256(&partial, spec.sha256)? {
        let _ = fs::remove_file(&partial);
        return Err("SHA-256 verification failed for downloaded Parakeet model".to_string());
    }

    if target.exists() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&partial, &target).map_err(|e| format!("Failed to install model: {e}"))?;
    Ok(target)
}

pub fn verify_sha256(path: &Path, expected_hex: &str) -> Result<bool, String> {
    let mut file = File::open(path).map_err(|e| format!("Open error: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(actual.eq_ignore_ascii_case(expected_hex))
}
