//! Full local speech model catalog and custom `.gguf` import validation (M2).

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechModelEntry {
    pub id: String,
    pub display_name: String,
    pub family: String,
    pub languages: String,
    pub approx_size_mb: u64,
    pub license: String,
    pub supports_streaming: bool,
    pub installed: bool,
    pub custom_path: Option<String>,
}

const GGUF_MAGIC: &[u8; 4] = b"GGUF";
const CUSTOM_REGISTRY_FILE: &str = "custom_asr_models.json";

fn custom_registry_path() -> PathBuf {
    crate::voice::asr::parakeet::models_dir().join(CUSTOM_REGISTRY_FILE)
}

/// Validate that `path` exists, is non-empty, ends with `.gguf`, and starts with GGUF magic bytes.
pub fn validate_gguf_file(path: &Path) -> Result<u64, String> {
    if !path.is_file() {
        return Err(format!("Model file does not exist: {}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "gguf" {
        return Err("Custom ASR model must have a .gguf extension".to_string());
    }
    let mut f = File::open(path).map_err(|e| format!("Failed to open model file: {e}"))?;
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic)
        .map_err(|_| "File is too small to be a valid GGUF model".to_string())?;
    if &magic != GGUF_MAGIC {
        return Err("Invalid GGUF header (missing 'GGUF' magic bytes)".to_string());
    }
    let len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(len)
}

pub fn load_custom_models_from(path: &Path) -> Vec<SpeechModelEntry> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<SpeechModelEntry>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_custom_models_to(path: &Path, items: &[SpeechModelEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    crate::utils::write_atomic(path, &json)
}

pub fn list_speech_models() -> Vec<SpeechModelEntry> {
    let parakeet_en_installed = crate::voice::asr::parakeet::model_path_for(
        crate::voice::asr::ParakeetModelId::ParakeetUnifiedEn,
    )
    .is_file();
    let parakeet_v3_installed = crate::voice::asr::parakeet::model_path_for(
        crate::voice::asr::ParakeetModelId::ParakeetV3,
    )
    .is_file();

    let mut catalog = vec![
        SpeechModelEntry {
            id: "parakeet_unified_en".into(),
            display_name: "Parakeet Unified EN (0.6B Q8_0)".into(),
            family: "Parakeet".into(),
            languages: "English".into(),
            approx_size_mb: 697,
            license: "CC-BY-4.0".into(),
            supports_streaming: false,
            installed: parakeet_en_installed,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "parakeet_v3".into(),
            display_name: "Parakeet v3 Multilingual (0.6B Q8_0)".into(),
            family: "Parakeet".into(),
            languages: "25 European languages".into(),
            approx_size_mb: 705,
            license: "CC-BY-4.0".into(),
            supports_streaming: false,
            installed: parakeet_v3_installed,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "parakeet_v2_en".into(),
            display_name: "Parakeet TDT v2 EN (0.6B Q8_0)".into(),
            family: "Parakeet".into(),
            languages: "English".into(),
            approx_size_mb: 640,
            license: "CC-BY-4.0".into(),
            supports_streaming: false,
            installed: false,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "whisper_large_v3_turbo".into(),
            display_name: "Whisper Large v3 Turbo (GGUF)".into(),
            family: "Whisper".into(),
            languages: "99 languages".into(),
            approx_size_mb: 834,
            license: "MIT".into(),
            supports_streaming: false,
            installed: false,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "qwen3_asr_0_6b".into(),
            display_name: "Qwen3-ASR 0.6B (GGUF)".into(),
            family: "Qwen3-ASR".into(),
            languages: "Multilingual".into(),
            approx_size_mb: 610,
            license: "Apache-2.0".into(),
            supports_streaming: true,
            installed: false,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "qwen3_asr_1_7b".into(),
            display_name: "Qwen3-ASR 1.7B (GGUF)".into(),
            family: "Qwen3-ASR".into(),
            languages: "Multilingual".into(),
            approx_size_mb: 1750,
            license: "Apache-2.0".into(),
            supports_streaming: true,
            installed: false,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "nemotron_speech_3_5".into(),
            display_name: "Nemotron Speech 3.5 (GGUF)".into(),
            family: "Nemotron".into(),
            languages: "English".into(),
            approx_size_mb: 980,
            license: "NVIDIA Open Model".into(),
            supports_streaming: true,
            installed: false,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "granite_speech_5".into(),
            display_name: "Granite Speech 5 (GGUF)".into(),
            family: "Granite".into(),
            languages: "Multilingual".into(),
            approx_size_mb: 1200,
            license: "Apache-2.0".into(),
            supports_streaming: false,
            installed: false,
            custom_path: None,
        },
        SpeechModelEntry {
            id: "cohere_transcribe_2".into(),
            display_name: "Cohere Transcribe 2 (GGUF)".into(),
            family: "Cohere".into(),
            languages: "Multilingual".into(),
            approx_size_mb: 1100,
            license: "Apache-2.0".into(),
            supports_streaming: false,
            installed: false,
            custom_path: None,
        },
    ];

    let custom = load_custom_models_from(&custom_registry_path());
    catalog.extend(custom);
    catalog
}

pub fn import_custom_asr_model(path: &Path, display_name: Option<&str>) -> Result<SpeechModelEntry, String> {
    let bytes = validate_gguf_file(path)?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom_asr");
    let clean_id: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .take(40)
        .collect();
    let entry = SpeechModelEntry {
        id: format!("custom_{clean_id}"),
        display_name: display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(stem)
            .to_string(),
        family: "Custom".into(),
        languages: "Custom".into(),
        approx_size_mb: (bytes / (1024 * 1024)).max(1),
        license: "User-supplied".into(),
        supports_streaming: false,
        installed: true,
        custom_path: Some(path.to_string_lossy().to_string()),
    };

    let reg = custom_registry_path();
    let mut items = load_custom_models_from(&reg);
    items.retain(|m| m.id != entry.id);
    items.push(entry.clone());
    save_custom_models_to(&reg, &items)?;
    Ok(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gguf_validation_accepts_magic_and_rejects_bad_files() {
        let dir = std::env::temp_dir().join(format!("dex_gguf_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);

        let valid = dir.join("fixture.gguf");
        fs::write(&valid, b"GGUF\x03\x00\x00\x00test-fixture-bytes").unwrap();
        assert!(validate_gguf_file(&valid).is_ok());

        let bad_magic = dir.join("bad.gguf");
        fs::write(&bad_magic, b"NOTG1234").unwrap();
        assert!(validate_gguf_file(&bad_magic).is_err());

        let bad_ext = dir.join("wrong.bin");
        fs::write(&bad_ext, b"GGUF\x03\x00\x00\x00").unwrap();
        assert!(validate_gguf_file(&bad_ext).is_err());

        assert!(list_speech_models().len() >= 8);
        let _ = fs::remove_dir_all(&dir);
    }
}
