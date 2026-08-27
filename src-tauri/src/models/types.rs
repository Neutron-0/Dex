//! Domain types and schemas for Local Model Management

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCategory {
    Asr,
    Llm,
    Vision,
    Embedding,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", content = "details", rename_all = "snake_case")]
pub enum ModelStatus {
    NotInstalled,
    Installed { local_path: String, size_bytes: u64 },
    Downloading { percent: f32, bytes_downloaded: u64, total_bytes: u64 },
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSpec {
    pub id: String,
    pub name: String,
    pub category: ModelCategory,
    pub description: String,
    pub size_mb: u32,
    pub filename: String,
    pub download_url: String,
    pub is_active: bool,
    pub status: ModelStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDownloadProgress {
    pub model_id: String,
    pub percent: f32,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
}
