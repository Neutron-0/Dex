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

// ---------------------------------------------------------------------------
// Data portability & deletion (privacy compliance)
// ---------------------------------------------------------------------------

fn dex_data_dir() -> std::path::PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("Dex")
}

/// Redact credentials from a serialized settings value before export.
fn redact_settings(raw: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(mut value) => {
            if let Some(obj) = value.as_object_mut() {
                for key in ["api_key", "laya_api_key", "vision_api_key", "stt_api_key"] {
                    if obj.contains_key(key) {
                        obj.insert(key.to_string(), serde_json::Value::String("<redacted>".into()));
                    }
                }
            }
            serde_json::to_string_pretty(&value).unwrap_or_else(|_| raw.to_string())
        }
        Err(_) => raw.to_string(),
    }
}

/// Write every locally stored user datum to a folder. API keys are redacted;
/// the file is meant to be readable by the user, not a backup of secrets.
#[tauri::command]
pub async fn export_user_data(destination: Option<String>) -> Result<String, String> {
    let db = crate::storage::Database::shared()
        .ok_or_else(|| "Local database is not available".to_string())?;
    let snapshot = db.export_snapshot()?;

    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = destination
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            dirs::document_dir()
                .unwrap_or_else(dex_data_dir)
                .join(format!("Dex-export-{stamp}"))
        });
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create export folder: {e}"))?;

    let mut settings_written = false;
    let mut other_kv = Vec::new();
    for (key, value) in &snapshot.kv {
        if key == "app_settings" {
            std::fs::write(dir.join("settings.json"), redact_settings(value))
                .map_err(|e| format!("Cannot write settings.json: {e}"))?;
            settings_written = true;
        } else {
            other_kv.push((key.clone(), value.clone()));
        }
    }
    if !settings_written {
        std::fs::write(dir.join("settings.json"), "{}").map_err(|e| e.to_string())?;
    }

    let history = serde_json::json!({
        "exported_at": snapshot.exported_at,
        "executions": snapshot.executions,
        "memories": snapshot.memories.iter().map(|(k, v)| serde_json::json!({ "key": k, "value": v })).collect::<Vec<_>>(),
        "state": other_kv,
    });
    std::fs::write(
        dir.join("history.json"),
        serde_json::to_string_pretty(&history).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write history.json: {e}"))?;

    // Copy the loose JSON stores the app keeps outside SQLite.
    let data_dir = dex_data_dir();
    for name in ["dictionary.json", "privacy.json", "timeline.json", "personalization.json"] {
        let source = data_dir.join(name);
        if source.exists() {
            let _ = std::fs::copy(&source, dir.join(name));
        }
    }

    let readme = "Dex data export\n\
================\n\n\
settings.json   provider/model/persona; API keys are redacted.\n\
history.json    execution history, semantic memory and remaining state.\n\
dictionary.json personal dictionary (if present).\n\
privacy.json    privacy policy (if present).\n\
timeline.json   recent activity timeline (if present).\n\n\
This folder is a user-readable export, not a restorable backup of secrets.\n";
    std::fs::write(dir.join("README.txt"), readme).map_err(|e| e.to_string())?;

    log::info!(target: "privacy", "user data exported to {}", dir.display());
    Ok(dir.display().to_string())
}

/// Delete local history, memory, dictionary and timeline. With
/// `include_settings` the encrypted provider key and all preferences go too.
#[tauri::command]
pub async fn delete_user_data(include_settings: bool) -> Result<(), String> {
    let db = crate::storage::Database::shared()
        .ok_or_else(|| "Local database is not available".to_string())?;
    db.clear_user_data(include_settings)?;

    let data_dir = dex_data_dir();
    for name in ["dictionary.json", "timeline.json", "personalization.json"] {
        let _ = std::fs::remove_file(data_dir.join(name));
    }
    if include_settings {
        let _ = std::fs::remove_file(data_dir.join("privacy.json"));
    }

    log::warn!(
        target: "privacy",
        "user data deleted (include_settings={include_settings}); restart for a clean state"
    );
    Ok(())
}
