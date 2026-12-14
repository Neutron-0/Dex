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
    // Execution goals and remaining kv values are user text that may embed
    // pasted secrets; sanitize them like memories (the export is meant to
    // be shareable for support, per its README).
    let executions: Vec<serde_json::Value> = snapshot
        .executions
        .iter()
        .map(|e| {
            let mut v = serde_json::to_value(e).unwrap_or(serde_json::Value::Null);
            if let Some(goal) = v.get("goal").and_then(|g| g.as_str()).map(|g| g.to_string()) {
                v["goal"] = serde_json::Value::String(gate.sanitize_text(&goal));
            }
            v
        })
        .collect();
    let other_kv: Vec<(String, String)> = other_kv
        .into_iter()
        .map(|(k, v)| (k, gate.sanitize_text(&v)))
        .collect();
    let history = serde_json::json!({
        "exported_at": snapshot.exported_at,
        "executions": executions,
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
    let mut copy_failures: Vec<String> = Vec::new();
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
            if let Err(e) = std::fs::copy(&source, dir.join(name)) {
                // Never swallow this: a silently missing file turns a data
                // export into an incomplete copy of the user's data.
                copy_failures.push(format!("{name}: {e}"));
            }
        }
    }
    // The semantic-memory JSON mirror (config_dir/dex-pet/memory.json) can
    // hold entries the database snapshot does not (the store falls back to
    // the mirror when the DB has no rows) — export it too.
    if let Some(memory_mirror) = dirs::config_dir().map(|d| d.join("dex-pet").join("memory.json")) {
        if memory_mirror.exists() {
            if let Err(e) = std::fs::copy(&memory_mirror, dir.join("memory.json")) {
                copy_failures.push(format!("memory.json: {e}"));
            }
        }
    }
    // Learned skills are user data too: the manifest carries the user's
    // intents and the custom folder carries the scripts they produced.
    let skills_dir = crate::skills::SkillManager::resolve_skills_dir();
    let manifest = skills_dir.join("skills.json");
    if manifest.exists() {
        if let Err(e) = std::fs::copy(&manifest, dir.join("skills.json")) {
            copy_failures.push(format!("skills.json: {e}"));
        }
    }
    let custom_dir = skills_dir.join("custom");
    if custom_dir.is_dir() {
        let scripts_dir = dir.join("skills");
        if let Err(e) = std::fs::create_dir_all(&scripts_dir) {
            copy_failures.push(format!("skills/: {e}"));
        } else if let Ok(entries) = std::fs::read_dir(&custom_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Err(e) = std::fs::copy(&path, scripts_dir.join(entry.file_name())) {
                        copy_failures.push(format!("skills/{}: {e}", entry.file_name().to_string_lossy()));
                    }
                }
            }
        }
    }

    let readme = "Dex data export\n\
================\n\n\
settings.json   provider/model/persona; API keys are redacted.\n\
history.json    execution history, semantic memory and remaining state.\n\
dictionary.json personal dictionary (if present).\n\
language_profile.json dictation formatting preferences (if present).\n\
privacy.json    privacy policy (if present).\n\
timeline.json   recent activity timeline (if present).\n\
personalization.json personalization profile (if present).\n\
memory.json     semantic-memory JSON mirror (if present).\n\
skills.json     learned-skill catalog (if present).\n\
skills/         scripts of the learned skills (if present).\n\n\
This folder is a user-readable export, not a restorable backup of secrets.\n";
    std::fs::write(dir.join("README.txt"), readme).map_err(|e| e.to_string())?;

    if !copy_failures.is_empty() {
        // The export itself succeeded, but some loose stores could not be
        // copied — report it instead of returning a clean-looking path.
        log::warn!(
            target: "privacy",
            "user data export completed with {} unreadable file(s): {}",
            copy_failures.len(),
            copy_failures.join("; ")
        );
        return Err(format!(
            "Export written to {} but some files could not be copied: {}",
            dir.display(),
            copy_failures.join("; ")
        ));
    }

    log::info!(target: "privacy", "user data exported to {}", dir.display());
    Ok(dir.display().to_string())
}

/// Remove a file if it exists, recording any real failure.
/// A missing file is not a failure (the wipe goal is met); a file that
/// could not be removed (locked, permission denied, read-only volume) is
/// a failure — silently ignoring it means the wiped datum resurrects on
/// the next start.
fn remove_file_if_present(path: &std::path::Path, failures: &mut Vec<String>) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => failures.push(format!("{}: {e}", path.display())),
    }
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
    skills: State<'_, crate::commands::skills::SkillManagerHandle>,
) -> Result<(), String> {
    // Refuse mid-run: a live execution re-saves its history summary when
    // it finalizes, resurrecting wiped data after the wipe reported success.
    if runtime.has_live_execution().await {
        return Err(
            "An execution is currently running. Cancel or finish it first, then delete your data."
                .to_string(),
        );
    }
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
    let mut failures: Vec<String> = Vec::new();
    {
        let pipeline = voice.0.lock().await;
        if let Err(e) = pipeline.dictionary.clear() {
            failures.push(format!("dictionary cache: {e}"));
        }
    }

    let data_dir = dex_data_dir();
    for name in [
        "dictionary.json",
        "language_profile.json",
        "timeline.json",
        "personalization.json",
    ] {
        remove_file_if_present(&data_dir.join(name), &mut failures);
    }
    // Dictionary, language profile and timeline actually persist under
    // config_dir/Dex (their stores resolve config_dir, not data_dir) —
    // delete those copies too, or they resurrect on restart.
    if let Some(config_dir) = dirs::config_dir() {
        for name in ["dictionary.json", "language_profile.json", "timeline.json"] {
            remove_file_if_present(&config_dir.join("Dex").join(name), &mut failures);
        }
    }
    // Semantic-memory JSON mirror lives under config_dir/dex-pet (see
    // native::memory::get_memory_file_path) — without removing it, the
    // DB-empty fallback in load_memories would resurrect every memory
    // right after a wipe.
    if let Some(memory_file) = dirs::config_dir()
        .map(|d| d.join("dex-pet").join("memory.json"))
    {
        remove_file_if_present(&memory_file, &mut failures);
    }
    if include_settings {
        remove_file_if_present(&data_dir.join("privacy.json"), &mut failures);
        // Learned skills are user-authored code plus the intent text that
        // produced it. A "delete everything" wipe that left them behind
        // would resurrect the user's private automations on the next start.
        if let Err(e) = skills.0.purge_user_skills() {
            failures.push(format!("learned skills: {e}"));
        }
        // Settings dual-write to a confy file; load_settings falls back to
        // it when the DB kv row is gone, so a full wipe must remove it too
        // or every preference (incl. encrypted keys) resurrects.
        match confy::get_configuration_file_path("dex-pet", "config") {
            Ok(confy_path) => remove_file_if_present(&confy_path, &mut failures),
            Err(e) => failures.push(format!("confy settings path: {e}")),
        }
        // Reset the live privacy policy to defaults so the in-memory gate
        // matches the wiped store without a restart.
        if let Err(e) = crate::privacy::PrivacyGate::shared()
            .update_policy(crate::privacy::PrivacyPolicy::default())
        {
            failures.push(format!("privacy policy reset: {e}"));
        }
        // Dictation preferences are settings: reset the live profile under the
        // pipeline lock so a concurrent update cannot re-persist wiped values.
        {
            let mut pipeline = voice.0.lock().await;
            pipeline.profile = crate::voice::LanguageProfile::default();
        }
        // Same for personalization: reset the live profile to defaults
        // (persisted as defaults) so the next mapping update cannot
        // resurrect the wiped profile from RAM.
        if let Err(e) = personalization
            .update_profile(crate::personalization::PersonalizationProfile::default())
        {
            failures.push(format!("personalization reset: {e}"));
        }
    }

    log::warn!(
        target: "privacy",
        "user data deleted (include_settings={include_settings}); restart for a clean state"
    );

    if !failures.is_empty() {
        // The wipe did not fully take: some stores could not be removed or
        // reset. Reporting this is the difference between "your data is
        // gone" and "your data is still on disk and will come back".
        log::error!(
            target: "privacy",
            "user data deletion incomplete: {}",
            failures.join("; ")
        );
        return Err(format!(
            "Some data could not be deleted and may reappear after restart: {}",
            failures.join("; ")
        ));
    }
    Ok(())
}
