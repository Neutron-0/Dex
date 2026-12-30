//! Tauri IPC Command Handlers for Onboarding & Diagnostics

use crate::onboarding::{
    EnvironmentInspector, EnvironmentReport, OnboardingManager, OnboardingStatus,
    PreflightReport,
};
use crate::privacy::PrivacyGate;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_onboarding_status(
    manager: State<'_, Arc<OnboardingManager>>,
) -> Result<OnboardingStatus, String> {
    Ok(manager.get_status())
}

#[tauri::command]
pub async fn complete_onboarding(
    default_provider: String,
    manager: State<'_, Arc<OnboardingManager>>,
) -> Result<(), String> {
    manager.complete_onboarding(default_provider)
}

#[tauri::command]
pub async fn get_environment_report(
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<EnvironmentReport, String> {
    let policy = gate.get_policy();
    // inspect() enumerates audio devices + loads settings: keep that
    // blocking work off the async runtime workers.
    tokio::task::spawn_blocking(move || EnvironmentInspector::inspect(&policy))
        .await
        .map_err(|e| format!("Environment inspection task failed: {e}"))
}

#[tauri::command]
pub async fn reset_onboarding(
    manager: State<'_, Arc<OnboardingManager>>,
) -> Result<(), String> {
    manager.reset_onboarding()
}

/// Interactive hardware/OS preflight used by onboarding and Settings.
#[tauri::command]
pub async fn run_preflight() -> Result<PreflightReport, String> {
    // preflight() does full System/disk scans — blocking work that must
    // not stall async runtime workers.
    tokio::task::spawn_blocking(EnvironmentInspector::preflight)
        .await
        .map_err(|e| format!("Preflight task failed: {e}"))
}

#[tauri::command]
pub fn get_log_directory() -> String {
    crate::logging::log_dir().display().to_string()
}

/// Open the log folder in Explorer so a user can attach logs to a report.
#[tauri::command]
pub fn open_log_directory() -> Result<(), String> {
    let dir = crate::logging::log_dir();
    // A failed mkdir means Explorer would open a non-existent folder and
    // the user would see nothing at all — report the real error.
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create log directory '{}': {e}", dir.display()))?;
    std::process::Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to open log directory: {e}"))
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DetectedLocalPaths {
    pub llama_binary_path: Option<String>,
    pub llama_model_path: Option<String>,
    pub llama_mmproj_path: Option<String>,
    pub vosk_model_path: Option<String>,
    pub models_root_dir: String,
}

pub fn discover_local_paths() -> DetectedLocalPaths {
    use std::path::PathBuf;
    let settings = crate::state::settings::load_settings();
    let models_root = dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Dex")
        .join("models");

    let resolved_bin = crate::llama_server::LlamaServerManager::resolve_binary_path(&settings.llama_binary_path);
    let llama_binary_path = if resolved_bin.is_file() {
        Some(resolved_bin.to_string_lossy().to_string())
    } else {
        None
    };

    let mut search_dirs = vec![models_root.clone(), models_root.join("llm")];
    if let Some(d) = dirs::data_dir() {
        search_dirs.push(d.join("Dex").join("models"));
    }
    if let Some(home) = dirs::home_dir() {
        search_dirs.push(home.join("Models"));
        search_dirs.push(home.join("models"));
        search_dirs.push(home.join(".cache").join("lm-studio"));
    }
    search_dirs.push(PathBuf::from("models"));

    let mut found_model: Option<String> = None;
    let mut found_mmproj: Option<String> = None;
    for dir in &search_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !name.ends_with(".gguf") {
                continue;
            }
            if found_mmproj.is_none() && name.contains("mmproj") {
                found_mmproj = Some(path.to_string_lossy().to_string());
            } else if found_model.is_none() && (name.contains("holo") || !name.contains("parakeet")) {
                found_model = Some(path.to_string_lossy().to_string());
            }
        }
    }

    let vosk_candidates = [
        PathBuf::from("models/vosk-model-small-en-us-0.15"),
        dirs::data_dir()
            .map(|d| d.join("Dex").join("models").join("vosk-model-small-en-us-0.15"))
            .unwrap_or_default(),
        models_root.join("vosk-model-small-en-us-0.15"),
    ];
    let vosk_model_path = vosk_candidates
        .into_iter()
        .find(|p| p.exists() && p.join("am").exists())
        .map(|p| p.to_string_lossy().to_string());

    DetectedLocalPaths {
        llama_binary_path,
        llama_model_path: found_model,
        llama_mmproj_path: found_mmproj,
        vosk_model_path,
        models_root_dir: models_root.to_string_lossy().to_string(),
    }
}

#[tauri::command]
pub async fn detect_local_paths() -> Result<DetectedLocalPaths, String> {
    tokio::task::spawn_blocking(discover_local_paths)
        .await
        .map_err(|e| format!("Path detection failed: {e}"))
}
