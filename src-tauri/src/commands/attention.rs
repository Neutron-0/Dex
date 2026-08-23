//! Tauri IPC Commands for Attention & Diagnostics

use crate::attention::{AttentionDiagnostics, AttentionMode, DiagnosticSnapshot};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_attention_diagnostics(
    diagnostics: State<'_, Arc<AttentionDiagnostics>>,
) -> Result<DiagnosticSnapshot, String> {
    Ok(diagnostics.get_snapshot())
}

#[tauri::command]
pub async fn set_attention_mode(
    mode: String,
    diagnostics: State<'_, Arc<AttentionDiagnostics>>,
) -> Result<(), String> {
    let parsed = match mode.to_lowercase().as_str() {
        "focused" => AttentionMode::Focused,
        "silent" => AttentionMode::Silent,
        "dnd" | "do_not_disturb" => AttentionMode::DoNotDisturb,
        _ => AttentionMode::Normal,
    };
    diagnostics.set_mode(parsed);
    Ok(())
}
