//! Tauri IPC Command Handlers for Context Engine & Multi-Modal Window Grounding

use crate::context::{ContextEngine, ContextSnapshot};
use crate::privacy::{PrivacyGate, PurposeTag};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_context_snapshot(
    purpose: Option<PurposeTag>,
    context_engine: State<'_, Arc<ContextEngine>>,
    privacy_gate: State<'_, Arc<PrivacyGate>>,
) -> Result<ContextSnapshot, String> {
    let p = purpose.unwrap_or(PurposeTag::Diagnostics);
    Ok(context_engine.get_snapshot(p, &privacy_gate))
}

#[tauri::command]
pub async fn invalidate_context(
    context_engine: State<'_, Arc<ContextEngine>>,
) -> Result<(), String> {
    context_engine.invalidate();
    Ok(())
}
