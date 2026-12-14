//! Tauri IPC Command Handlers for Proactive Assistance & Pet Presence

use crate::proactive::{PetPresenceState, ProactiveEngine, ProactiveSuggestion};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub async fn get_proactive_suggestions(
    engine: State<'_, Arc<ProactiveEngine>>,
) -> Result<Vec<ProactiveSuggestion>, String> {
    Ok(engine.get_suggestions())
}

#[tauri::command]
pub async fn dismiss_suggestion(
    suggestion_id: String,
    engine: State<'_, Arc<ProactiveEngine>>,
) -> Result<bool, String> {
    Ok(engine.dismiss_suggestion(&suggestion_id))
}

#[tauri::command]
pub async fn accept_suggestion(
    suggestion_id: String,
    engine: State<'_, Arc<ProactiveEngine>>,
) -> Result<Option<String>, String> {
    let suggestions = engine.get_suggestions();
    let target = suggestions.iter().find(|s| s.id == suggestion_id);
    // Look the goal up WITHOUT dismissing: the caller starts the execution
    // first, and a failed start must leave the suggestion in the feed so
    // the user can retry. The frontend dismisses it after the run starts.
    Ok(target.and_then(|s| s.action_goal.clone()))
}

#[tauri::command]
pub async fn get_pet_state(
    engine: State<'_, Arc<ProactiveEngine>>,
) -> Result<PetPresenceState, String> {
    Ok(engine.get_pet_state())
}

#[tauri::command]
pub async fn set_pet_mood(
    mood: String,
    engine: State<'_, Arc<ProactiveEngine>>,
) -> Result<(), String> {
    engine.set_pet_mood(&mood);
    Ok(())
}

#[tauri::command]
pub async fn set_pet_speech_bubble(
    bubble: Option<String>,
    engine: State<'_, Arc<ProactiveEngine>>,
) -> Result<(), String> {
    engine.set_speech_bubble(bubble);
    Ok(())
}
