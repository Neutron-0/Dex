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
