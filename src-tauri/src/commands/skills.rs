//! IPC Command Handlers for Self-Engineering & Executable Skills

use crate::engine::llm::LlmClient;
use crate::skills::{SkillDefinition, SkillExecutionResult, SkillManager};
use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::State;

pub struct SkillManagerHandle(pub Arc<Mutex<SkillManager>>);

#[tauri::command]
pub async fn list_skills(
    skills_state: State<'_, SkillManagerHandle>,
) -> Result<Vec<SkillDefinition>, String> {
    let mgr = skills_state.0.lock().await;
    Ok(mgr.list_skills())
}

#[tauri::command]
pub async fn get_skill(
    skill_id: String,
    skills_state: State<'_, SkillManagerHandle>,
) -> Result<Option<SkillDefinition>, String> {
    let mgr = skills_state.0.lock().await;
    Ok(mgr.get_skill(&skill_id))
}

#[tauri::command]
pub async fn read_skill_code(
    skill_id: String,
    skills_state: State<'_, SkillManagerHandle>,
) -> Result<String, String> {
    let mgr = skills_state.0.lock().await;
    mgr.read_skill_code(&skill_id)
}

#[tauri::command]
pub async fn execute_skill(
    skill_id: String,
    extra_args: Option<String>,
    skills_state: State<'_, SkillManagerHandle>,
) -> Result<SkillExecutionResult, String> {
    let mgr = skills_state.0.lock().await;
    mgr.execute_skill(&skill_id, extra_args.as_deref()).await
}

#[tauri::command]
pub async fn learn_new_skill(
    name: String,
    description: String,
    triggers: Vec<String>,
    script_code: String,
    skills_state: State<'_, SkillManagerHandle>,
) -> Result<SkillDefinition, String> {
    let mgr = skills_state.0.lock().await;
    mgr.learn_new_skill(&name, &description, triggers, &script_code, "user")
}

#[tauri::command]
pub async fn self_engineer_skill(
    intent: String,
    instruction: String,
    skills_state: State<'_, SkillManagerHandle>,
) -> Result<SkillDefinition, String> {
    let llm = LlmClient::from_settings();
    let mgr = skills_state.0.lock().await;
    mgr.self_engineer_and_test(&intent, &instruction, &llm).await
}
