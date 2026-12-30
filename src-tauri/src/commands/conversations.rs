//! Tauri IPC Command Handlers for persisted conversations.

use crate::storage::db::{
    ConversationMessageRecord, ConversationRecord, ConversationWithMessages,
};
use crate::storage::Database;
use serde::Deserialize;

fn db_or_err() -> Result<std::sync::Arc<Database>, String> {
    Database::shared().ok_or_else(|| "Local database is unavailable".to_string())
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[tauri::command]
pub async fn list_conversations(
    include_archived: Option<bool>,
) -> Result<Vec<ConversationRecord>, String> {
    db_or_err()?.list_conversations(include_archived.unwrap_or(false))
}

#[tauri::command]
pub async fn create_conversation(
    id: Option<String>,
    title: Option<String>,
) -> Result<ConversationRecord, String> {
    let conv_id = id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("conv_{}", uuid::Uuid::new_v4()));
    let conv_title = title.unwrap_or_else(|| "New conversation".to_string());
    db_or_err()?.create_conversation(&conv_id, &conv_title, now_ms())
}

#[tauri::command]
pub async fn get_conversation(id: String) -> Result<Option<ConversationWithMessages>, String> {
    db_or_err()?.get_conversation(&id)
}

#[tauri::command]
pub async fn rename_conversation(id: String, title: String) -> Result<(), String> {
    db_or_err()?.rename_conversation(&id, &title, now_ms())
}

#[tauri::command]
pub async fn pin_conversation(id: String, pinned: bool) -> Result<(), String> {
    db_or_err()?.set_conversation_pinned(&id, pinned)
}

#[tauri::command]
pub async fn archive_conversation(id: String, archived: bool) -> Result<(), String> {
    db_or_err()?.set_conversation_archived(&id, archived)
}

#[tauri::command]
pub async fn delete_conversation(id: String) -> Result<(), String> {
    db_or_err()?.delete_conversation(&id)
}

#[derive(Debug, Deserialize)]
pub struct ConversationMessageInput {
    pub id: String,
    pub role: String,
    pub content: String,
    pub timestamp_ms: i64,
    pub execution_id: Option<String>,
    pub status: Option<String>,
    pub steps_json: Option<String>,
}

#[tauri::command]
pub async fn upsert_conversation_message(
    conversation_id: String,
    message: ConversationMessageInput,
) -> Result<(), String> {
    let record = ConversationMessageRecord {
        id: message.id,
        conversation_id,
        role: message.role,
        content: message.content,
        timestamp_ms: message.timestamp_ms,
        execution_id: message.execution_id,
        status: message.status,
        steps_json: message.steps_json,
    };
    db_or_err()?.upsert_conversation_message(&record)
}
