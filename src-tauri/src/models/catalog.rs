//! Authoritative Local Model Catalog

use super::types::{ModelCategory, ModelSpec, ModelStatus};

pub struct ModelCatalog;

impl ModelCatalog {
    /// Return the list of supported built-in models
    pub fn get_standard_models() -> Vec<ModelSpec> {
        vec![
            ModelSpec {
                id: "vosk-small-en-us".to_string(),
                name: "Vosk Small English (0.15)".to_string(),
                category: ModelCategory::Asr,
                description: "Lightweight offline ASR engine (~50MB RAM). Ideal for real-time dictation and local command routing.".to_string(),
                size_mb: 40,
                filename: "vosk-model-small-en-us-0.15".to_string(),
                download_url: "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip".to_string(),
                is_active: true,
                status: ModelStatus::NotInstalled,
            },
            ModelSpec {
                id: "vosk-en-us-0.22".to_string(),
                name: "Vosk Large English (0.22)".to_string(),
                category: ModelCategory::Asr,
                description: "High-accuracy offline ASR engine (~1.8GB). Recommended for technical transcription and developer dictation.".to_string(),
                size_mb: 1800,
                filename: "vosk-model-en-us-0.22".to_string(),
                download_url: "https://alphacephei.com/vosk/models/vosk-model-en-us-0.22.zip".to_string(),
                is_active: false,
                status: ModelStatus::NotInstalled,
            },
            ModelSpec {
                id: "whisper-base-en-ggml".to_string(),
                name: "Whisper Base English (GGML)".to_string(),
                category: ModelCategory::Asr,
                description: "OpenAI Whisper Base model quantized via Whisper.cpp for offline speech transcription.".to_string(),
                size_mb: 148,
                filename: "ggml-base.en.bin".to_string(),
                download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin".to_string(),
                is_active: false,
                status: ModelStatus::NotInstalled,
            },
            ModelSpec {
                id: "whisper-small-en-ggml".to_string(),
                name: "Whisper Small English (GGML)".to_string(),
                category: ModelCategory::Asr,
                description: "High-precision Whisper Small quantized model for developer-focused vocabulary.".to_string(),
                size_mb: 488,
                filename: "ggml-small.en.bin".to_string(),
                download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin".to_string(),
                is_active: false,
                status: ModelStatus::NotInstalled,
            },
            ModelSpec {
                id: "minicpm-v-2_6".to_string(),
                name: "MiniCPM-V 2.6 (DeskPet SLM)".to_string(),
                category: ModelCategory::Vision,
                description: "Multimodal small language model for desktop companion UI, live screen analysis, and pet behavior.".to_string(),
                size_mb: 5800,
                filename: "MiniCPM-V-2_6".to_string(),
                download_url: "https://huggingface.co/openbmb/MiniCPM-V-2_6".to_string(),
                is_active: false,
                status: ModelStatus::NotInstalled,
            },
        ]
    }
}
