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
/// Walks nested objects/arrays: per-provider keys live under
/// `providers.<id>.api_key`, which the old top-level-only pass leaked.
fn redact_settings(raw: &str) -> String {
    fn redact_value(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(map) => {
                for (key, val) in map.iter_mut() {
                    if matches!(
                        key.as_str(),
                        "api_key" | "laya_api_key" | "vision_api_key" | "stt_api_key"
                    ) {
                        *val = serde_json::Value::String("<redacted>".into());
                    } else {
                        redact_value(val);
                    }
                }
            }
            serde_json::Value::Array(items) => {
                for item in items.iter_mut() {
                    redact_value(item);
                }
            }
            _ => {}
        }
    }

    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(mut value) => {
            redact_value(&mut value);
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

    let gate = crate::privacy::PrivacyGate::shared();
    let history = serde_json::json!({
        "exported_at": snapshot.exported_at,
        "executions": snapshot.executions,
        // Memory values are user facts that may contain pasted secrets;
        // run them through the redactor like every other egress path.
        "memories": snapshot.memories.iter().map(|(k, v)| serde_json::json!({ "key": k, "value": gate.sanitize_text(v) })).collect::<Vec<_>>(),
        "state": other_kv,
    });
    std::fs::write(
        dir.join("history.json"),
        serde_json::to_string_pretty(&history).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write history.json: {e}"))?;

    // Copy the loose JSON stores the app keeps outside SQLite. Dictionary,
    // language profile and timeline live under config_dir/Dex (their stores
    // resolve config_dir); privacy/personalization under data_dir/Dex. Check both.
    let data_dir = dex_data_dir();
    let config_dir = dirs::config_dir().map(|d| d.join("Dex"));
    for name in [
        "dictionary.json",
        "language_profile.json",
        "privacy.json",
        "timeline.json",
        "personalization.json",
    ] {
        let source = data_dir
            .join(name)
            .exists()
            .then(|| data_dir.join(name))
            .or_else(|| config_dir.as_ref().map(|d| d.join(name)).filter(|p| p.exists()));
        if let Some(source) = source {
            let _ = std::fs::copy(&source, dir.join(name));
        }
    }

    let readme = "Dex data export\n\
================\n\n\
settings.json   provider/model/persona; API keys are redacted.\n\
history.json    execution history, semantic memory and remaining state.\n\
dictionary.json personal dictionary (if present).\n\
language_profile.json dictation formatting preferences (if present).\n\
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
pub async fn delete_user_data(
    include_settings: bool,
    runtime: State<'_, crate::engine::ExecutionRuntime>,
    timeline: State<'_, Arc<crate::activity::TimelineStore>>,
    voice: State<'_, crate::commands::voice::VoicePipelineHandle>,
    personalization: State<'_, Arc<crate::personalization::PersonalizationManager>>,
) -> Result<(), String> {
    let db = crate::storage::Database::shared()
        .ok_or_else(|| "Local database is not available".to_string())?;
    db.clear_user_data(include_settings)?;

    // Clear in-memory caches too, or deleted runs/timeline items would
    // resurrect from RAM (get_history merges memory over DB). A live
    // execution is left running by clear_finished_caches.
    runtime.clear_finished_caches().await;
    timeline.clear();

    // Clear the live pipeline's in-memory dictionary as well, or the next
    // add_term would re-persist every wiped term.
    {
        let pipeline = voice.0.lock().await;
        let _ = pipeline.dictionary.clear();
    }

    let data_dir = dex_data_dir();
    for name in [
        "dictionary.json",
        "language_profile.json",
        "timeline.json",
        "personalization.json",
    ] {
        let _ = std::fs::remove_file(data_dir.join(name));
    }
    // Dictionary, language profile and timeline actually persist under
    // config_dir/Dex (their stores resolve config_dir, not data_dir) —
    // delete those copies too, or they resurrect on restart.
    if let Some(config_dir) = dirs::config_dir() {
        for name in ["dictionary.json", "language_profile.json", "timeline.json"] {
            let _ = std::fs::remove_file(config_dir.join("Dex").join(name));
        }
    }
    // Semantic-memory JSON mirror lives under config_dir/dex-pet (see
    // native::memory::get_memory_file_path) — without removing it, the
    // DB-empty fallback in load_memories would resurrect every memory
    // right after a wipe.
    if let Some(memory_file) = dirs::config_dir()
        .map(|d| d.join("dex-pet").join("memory.json"))
    {
        let _ = std::fs::remove_file(memory_file);
    }
    if include_settings {
        let _ = std::fs::remove_file(data_dir.join("privacy.json"));
        // Settings dual-write to a confy file; load_settings falls back to
        // it when the DB kv row is gone, so a full wipe must remove it too
        // or every preference (incl. encrypted keys) resurrects.
        if let Ok(confy_path) = confy::get_configuration_file_path("dex-pet", "config") {
            let _ = std::fs::remove_file(confy_path);
        }
        // Reset the live privacy policy to defaults so the in-memory gate
        // matches the wiped store without a restart.
        let _ = crate::privacy::PrivacyGate::shared()
            .update_policy(crate::privacy::PrivacyPolicy::default());
        // Dictation preferences are settings: reset the live profile under the
        // pipeline lock so a concurrent update cannot re-persist wiped values.
        {
            let mut pipeline = voice.0.lock().await;
            pipeline.profile = crate::voice::LanguageProfile::default();
        }
        // Same for personalization: reset the live profile to defaults
        // (persisted as defaults) so the next mapping update cannot
        // resurrect the wiped profile from RAM.
        let _ = personalization
            .update_profile(crate::personalization::PersonalizationProfile::default());
    }

    log::warn!(
        target: "privacy",
        "user data deleted (include_settings={include_settings}); restart for a clean state"
    );
    Ok(())
}
