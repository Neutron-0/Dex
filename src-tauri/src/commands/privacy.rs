//! Tauri IPC Command Handlers for Privacy, Egress & Feature Flags

use crate::privacy::{
    CapabilityResolver, ContextRequest, FeatureFlags, PrivacyGate, PrivacyPolicy, PurposeTag,
    ResolvedCapabilities, SignalType,
};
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
    fields: Option<Vec<String>>,
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<bool, String> {
    let mut req = ContextRequest::new(signal, purpose);
    if let Some(f) = fields {
        for field in f {
            req = req.with_field(field);
        }
    }
    Ok(gate.check_access(&req).is_ok())
}

#[tauri::command]
pub async fn resolve_feature_flags(
    flags: FeatureFlags,
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<ResolvedCapabilities, String> {
    let policy = gate.get_policy();
    Ok(CapabilityResolver::resolve(&flags, &policy))
}

#[tauri::command]
pub async fn validate_egress_payload(
    payload: String,
    destination: String,
    gate: State<'_, Arc<PrivacyGate>>,
) -> Result<String, String> {
    gate.validate_egress(&payload, &destination)
        .map_err(|e| e.to_string())
}
