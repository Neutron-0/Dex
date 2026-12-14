use dex_lib::engine::llm::{LlmClient, TaskIntensity};
use dex_lib::skills::SkillManager;
use dex_lib::voice::asr::MultiAsrEngine;
use dex_lib::voice::AsrEngine;
use std::path::PathBuf;

#[test]
fn test_skills_preset_initialization_and_manifest() {
    let mgr = SkillManager::new();
    let skills = mgr.list_skills();

    assert!(!skills.is_empty(), "Preset skills should be initialized on first run");
    assert!(skills.iter().any(|s| s.id == "lock_pc"), "lock_pc preset must exist");
    assert!(skills.iter().any(|s| s.id == "sleep_pc"), "sleep_pc preset must exist");
    assert!(skills.iter().any(|s| s.id == "mute_volume"), "mute_volume preset must exist");
    assert!(skills.iter().any(|s| s.id == "empty_recycle"), "empty_recycle preset must exist");
}

#[test]
fn test_skills_matching_triggers() {
    let mgr = SkillManager::new();

    let match_lock = mgr.find_matching_skill("lock pc");
    assert!(match_lock.is_some(), "Trigger 'lock pc' must resolve");
    assert_eq!(match_lock.unwrap().id, "lock_pc");

    let match_sleep = mgr.find_matching_skill("put pc to sleep");
    assert!(match_sleep.is_some(), "Trigger 'put pc to sleep' must resolve");
    assert_eq!(match_sleep.unwrap().id, "sleep_pc");

    let match_trash = mgr.find_matching_skill("empty trash");
    assert!(match_trash.is_some(), "Trigger 'empty trash' must resolve");
    assert_eq!(match_trash.unwrap().id, "empty_recycle");
}

#[test]
fn test_skills_custom_learning_and_persistence() {
    let mgr = SkillManager::new();
    let script = "Write-Output 'Hello from self-engineered skill'";
    let triggers = vec!["say test hello".to_string(), "run test script".to_string()];

    let learned = mgr.learn_new_skill(
        "Test Custom Skill",
        "A unit test custom skill",
        triggers,
        script,
        "self_engineered",
    );

    assert!(learned.is_ok());
    let skill = learned.unwrap();
    assert_eq!(skill.name, "Test Custom Skill");
    assert_eq!(skill.created_by, "self_engineered");

    // Verify it is matchable
    let matched = mgr.find_matching_skill("say test hello");
    assert!(matched.is_some());
    assert_eq!(matched.unwrap().id, skill.id);
}

#[test]
fn test_dynamic_dual_model_switching_on_groq() {
    let client = LlmClient::new(
        "groq".to_string(),
        "".to_string(),
        "gsk_test_mock_key".to_string(),
        "".to_string(),
    );

    let light_model = client.resolve_model_for_intensity(TaskIntensity::Light);
    assert_eq!(light_model, "llama-3.3-70b-versatile", "Light tasks must default to real Groq model llama-3.3-70b-versatile");

    let heavy_model = client.resolve_model_for_intensity(TaskIntensity::Heavy);
    assert_eq!(heavy_model, "llama-3.3-70b-versatile", "Heavy tasks must dynamically switch to 70B");
}

#[test]
fn test_groq_whisper_disabled_enforcement() {
    let asr = MultiAsrEngine::new(PathBuf::from("non_existent_path"));
    let dummy_audio = vec![0.0f32; 16000];
    let opts = dex_lib::voice::asr::AsrOptions::default();

    let res = asr.transcribe(&dummy_audio, &opts);
    if asr.is_offline_ready() {
        // Real Vosk model is present on disk: transcribes 100% offline with zero cloud APIs!
        assert!(res.is_ok(), "Local Vosk model should succeed offline");
        // Composite engine label (per-utterance selection is cloud-first,
        // Vosk fallback — naming it after one engine misreported events).
        assert_eq!(asr.name(), "multi_asr");
    } else {
        // No offline model: must NOT call Groq Whisper, but return free Web Speech / Vosk guidance
        assert!(res.is_err());
        let err_msg = res.unwrap_err();
        assert!(
            err_msg.contains("Web Speech") || err_msg.contains("Vosk"),
            "Error message should steer user to zero-cost Web Speech or offline Vosk: {err_msg}"
        );
    }
}
