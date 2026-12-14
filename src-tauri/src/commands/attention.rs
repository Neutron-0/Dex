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
    let parsed = match mode.trim().to_lowercase().as_str() {
        "normal" => AttentionMode::Normal,
        "focused" => AttentionMode::Focused,
        "silent" => AttentionMode::Silent,
        "dnd" | "do_not_disturb" => AttentionMode::DoNotDisturb,
        // Previously any typo ("silnet", "DND!") silently reset the mode to
        // Normal, i.e. a request to go quiet could *increase* interruptions.
        // Fail loudly instead of guessing.
        other => {
            return Err(format!(
                "Unknown attention mode '{other}' (expected normal, focused, silent, or do_not_disturb)"
            ))
        }
    };
    diagnostics.set_mode(parsed);
    Ok(())
}
