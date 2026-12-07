//! Automated Test Suite for Phase 9: Hands-Free & Local Model Management

use dex_lib::models::{ModelCatalog, ModelCategory, ModelManager, ModelStatus};
use dex_lib::voice::events::{DictationMode, VoiceSessionType};
use dex_lib::voice::asr::vosk::VoskEngine;
use dex_lib::voice::VoicePipeline;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn get_unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dex_model_test_{tag}_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[test]
fn test_model_catalog_discovery() {
    let models = ModelCatalog::get_standard_models();
    assert!(!models.is_empty());

    let vosk_small = models.iter().find(|m| m.id == "vosk-small-en-us");
    assert!(vosk_small.is_some());
    assert_eq!(vosk_small.unwrap().category, ModelCategory::Asr);

    let minicpm = models.iter().find(|m| m.id == "minicpm-v-2_6");
    assert!(minicpm.is_some());
    assert_eq!(minicpm.unwrap().category, ModelCategory::Vision);
}

#[test]
fn test_model_status_evaluation() {
    let temp_dir = get_unique_temp_dir("status");
    let manager = ModelManager::with_models_dir(temp_dir.clone());

    let models = manager.list_models();
    for model in &models {
        assert_eq!(model.status, ModelStatus::NotInstalled);
    }
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_model_manager_download_and_progress() {
    std::env::set_var("DEX_TEST_MODE", "1");
    let temp_dir = get_unique_temp_dir("download");
    let manager = Arc::new(ModelManager::with_models_dir(temp_dir.clone()));

    let progress_count = Arc::new(AtomicUsize::new(0));
    let progress_count_clone = progress_count.clone();

    let res = manager
        .start_download("whisper-base-en-ggml".to_string(), move |_p| {
            progress_count_clone.fetch_add(1, Ordering::Relaxed);
        })
        .await;

    assert!(res.is_ok());
    assert!(progress_count.load(Ordering::Relaxed) >= 5);

    // Verify model is now marked Installed
    let model = manager.get_model("whisper-base-en-ggml").unwrap();
    assert!(matches!(model.status, ModelStatus::Installed { .. }));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_model_activation_guards() {
    let temp_dir = get_unique_temp_dir("activation");
    let manager = ModelManager::with_models_dir(temp_dir.clone());

    // Cannot activate uninstalled model
    let res = manager.set_active_model("vosk-en-us-0.22");
    assert!(res.is_err());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_model_warmup_validation() {
    let temp_dir = get_unique_temp_dir("warmup");
    let manager = ModelManager::with_models_dir(temp_dir.clone());

    // Warmup fails on uninstalled model
    let res = manager.warmup_model("whisper-small-en-ggml");
    assert!(res.is_err());

    // Create a mock model file
    let mock_file = temp_dir.join("ggml-small.en.bin");
    std::fs::write(&mock_file, b"MOCK_MODEL_DATA").unwrap();

    let res_ok = manager.warmup_model("whisper-small-en-ggml");
    assert!(res_ok.is_ok());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_continuous_listening_dictation_mode() {
    let asr = Arc::new(VoskEngine::new(PathBuf::from("models/mock-model")));
    let (mut pipeline, _rx) = VoicePipeline::new(asr, -45.0, 600);

    let session_id = pipeline.start_session(DictationMode::Continuous, VoiceSessionType::Dictation);
    assert!(session_id.is_ok());

    let state = pipeline.get_state();
    assert_eq!(state, dex_lib::voice::events::VoiceState::Listening);

    pipeline.cancel_session();
}
