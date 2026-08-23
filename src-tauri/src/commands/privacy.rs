//! Tauri IPC Command Handlers for Privacy & Signal Permissions

use crate::privacy::{ContextRequest, PrivacyGate, PrivacyPolicy, PurposeTag, SignalType};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_privacy_policy(
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<PrivacyPolicy, String> {
    Ok(gate.get_policy())
}

#[tauri::command]
pub async fn update_privacy_policy(
    policy: PrivacyPolicy,
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<(), String> {
    gate.update_policy(policy)
}

#[tauri::command]
pub async fn check_signal_access(
    signal: SignalType,
    purpose: PurposeTag,
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<bool, String> {
    let req = ContextRequest::new(signal, purpose);
    Ok(gate.check_access(&req).is_ok())
}
