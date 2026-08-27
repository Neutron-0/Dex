//! Tauri IPC Command Handlers for Onboarding & Diagnostics

use crate::onboarding::{EnvironmentInspector, EnvironmentReport, OnboardingManager, OnboardingStatus};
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
    Ok(EnvironmentInspector::inspect(&policy))
}

#[tauri::command]
pub async fn reset_onboarding(
    manager: State<'_, Arc<OnboardingManager>>,
) -> Result<(), String> {
    manager.reset_onboarding()
}
