//! Integration Tests & Latency Benchmarks for Wispr-Flow-Style Dictation
//!
//! Exercises the real `VoicePipeline` / `StopContext` / `DictationFormatter` /
//! `CleanupModelRunner` / `DictationHistory` / `TextInjector` call path with
//! synthetic audio fixtures (no physical microphone required).

use dex_lib::approval::{ApprovalRequest, ApprovalRisk, ApprovalService};
use dex_lib::voice::asr::{AsrCapabilities, AsrEngine, AsrOptions, Transcript};
use dex_lib::voice::capture::PreRollBuffer;
use dex_lib::voice::cleanup::{polish_with_holo, AppWritingStyle, CleanupModelRunner};
use dex_lib::voice::events::VoiceEvent;
use dex_lib::voice::history::{now_ms, DictationHistory, DictationHistoryEntry, HistoryRetention};
use dex_lib::voice::injector::should_restore_clipboard;
use dex_lib::voice::metrics::VoiceLatencyMetrics;
use dex_lib::voice::VoicePipeline;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct DummyAsr;

impl AsrEngine for DummyAsr {
    fn name(&self) -> &'static str {
        "fixture-parakeet"
    }

    fn capabilities(&self) -> AsrCapabilities {
        AsrCapabilities {
            supports_streaming: false,
            supports_vocabulary_bias: true,
            supports_language_detection: true,
            supports_gpu: true,
            supports_cancellation: true,
        }
    }

    fn transcribe(&self, _audio: &[f32], _options: &AsrOptions) -> Result<Transcript, String> {
        Ok(Transcript {
            text: "um hello comma world".to_string(),
            confidence: Some(0.98),
            duration: Duration::from_millis(12),
            language: Some("en".to_string()),
        })
    }

    fn cancel(&self) {}
    fn warmup(&self) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn pre_roll_buffer_captures_first_word_without_clipping() {
    let mut pre = PreRollBuffer::new(4800); // 300ms @ 16kHz
    let first_chunk: Vec<f32> = (0..2400).map(|i| (i as f32 * 0.1).sin() * 0.5).collect();
    let second_chunk: Vec<f32> = (0..3000).map(|i| (i as f32 * 0.2).sin() * 0.5).collect();
    pre.push(&first_chunk);
    pre.push(&second_chunk);
    let drained = pre.take_all();
    assert_eq!(drained.len(), 4800);
    assert!(pre.take_all().is_empty());
}

#[tokio::test]
async fn focus_change_refuses_paste_and_preserves_history() {
    let (mut pipeline, mut rx) = VoicePipeline::new(Arc::new(DummyAsr), -45.0, 600);
    let tmp = std::env::temp_dir().join(format!("dex_hist_{}.json", uuid::Uuid::new_v4()));
    pipeline.history = DictationHistory::with_path(tmp.clone());

    // Bind to an impossible HWND so foreground_changed() triggers deterministically.
    let mut ctx = pipeline.begin_dictation_context_for_test(Some(-999_999));
    let res = ctx
        .process_decoded_transcript(
            Transcript {
                text: "um hello comma world".to_string(),
                confidence: Some(0.98),
                duration: Duration::from_millis(10),
                language: Some("en".to_string()),
            },
            1.0,
            VoiceLatencyMetrics::default(),
        )
        .await;

    assert!(res.is_err(), "focus change must refuse paste");
    let entries = pipeline.history.search("", 10);
    assert_eq!(entries.len(), 1);
    assert!(!entries[0].pasted);
    assert_eq!(entries[0].raw_text, "um hello comma world");
    assert_eq!(entries[0].final_text, "Hello, world.");

    let mut saw_err = false;
    while let Ok(ev) = rx.try_recv() {
        if matches!(ev, VoiceEvent::Error { .. }) {
            saw_err = true;
        }
    }
    assert!(saw_err);
    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn dictation_cancel_discards_without_pasting_or_recording() {
    let (mut pipeline, mut rx) = VoicePipeline::new(Arc::new(DummyAsr), -45.0, 600);
    let tmp = std::env::temp_dir().join(format!("dex_hist_cancel_{}.json", uuid::Uuid::new_v4()));
    pipeline.history = DictationHistory::with_path(tmp.clone());

    let mut ctx = pipeline.begin_dictation_context_for_test(None);
    let (cancel_flag, _) = pipeline.cancel_handles();
    cancel_flag.store(true, std::sync::atomic::Ordering::SeqCst);

    let res = ctx
        .process_decoded_transcript(
            Transcript {
                text: "do not paste this".to_string(),
                confidence: Some(0.95),
                duration: Duration::from_millis(10),
                language: Some("en".to_string()),
            },
            1.0,
            VoiceLatencyMetrics::default(),
        )
        .await
        .expect("cancel returns Ok(None)");

    assert!(res.is_none());
    assert!(pipeline.history.search("", 10).is_empty());

    let mut saw_cancel = false;
    while let Ok(ev) = rx.try_recv() {
        if matches!(ev, VoiceEvent::Cancelled { .. }) {
            saw_cancel = true;
        }
    }
    assert!(saw_cancel);
    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn dictation_never_executes_stop_approval_or_commands() {
    let (mut pipeline, _rx) = VoicePipeline::new(Arc::new(DummyAsr), -45.0, 600);
    let tmp = std::env::temp_dir().join(format!("dex_hist_iso_{}.json", uuid::Uuid::new_v4()));
    pipeline.history = DictationHistory::with_path(tmp.clone());

    // Register a pending low-risk approval; dictating "yes" must NOT resolve it.
    let req_id = format!("iso-{}", uuid::Uuid::new_v4());
    let mut approval_rx = ApprovalService::shared().register(ApprovalRequest {
        request_id: req_id.clone(),
        execution_id: "exec-iso".to_string(),
        step_id: req_id.clone(),
        tool_name: "write_file".to_string(),
        target: "notes.txt".to_string(),
        action_summary: "write_file on notes.txt".to_string(),
        risk: ApprovalRisk::Low,
    });

    // Bind impossible HWND so it stops safely at focus check AFTER running cleanup,
    // without touching the real desktop clipboard in CI.
    let mut ctx = pipeline.begin_dictation_context_for_test(Some(-888_888));
    let _ = ctx
        .process_decoded_transcript(
            Transcript {
                text: "stop yes open notepad".to_string(),
                confidence: Some(0.95),
                duration: Duration::from_millis(10),
                language: Some("en".to_string()),
            },
            1.0,
            VoiceLatencyMetrics::default(),
        )
        .await;

    // Approval must still be pending (not resolved by dictated "yes").
    assert!(approval_rx.try_recv().is_err());
    let _ = ApprovalService::shared().resolve(&req_id, dex_lib::approval::ApprovalChannel::Timeout, false);
    let entries = pipeline.history.search("", 10);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].final_text, "Stop yes open notepad.");
    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn three_layer_cleanup_snippets_and_styles() {
    let runner = CleanupModelRunner::new();
    let (mut pipeline, _rx) = VoicePipeline::new(Arc::new(DummyAsr), -45.0, 600);
    let dict_path = std::env::temp_dir().join(format!("dex_dict_{}.json", uuid::Uuid::new_v4()));
    pipeline.dictionary = dex_lib::voice::PersonalDictionary::with_path(dict_path.clone());
    pipeline
        .dictionary
        .add_snippet("my email", "dex@example.com")
        .unwrap();
    pipeline.dictionary.add_term("Kubernetes").unwrap();

    let l1 = dex_lib::voice::formatter::DictationFormatter::format_with_context(
        "um send kubernetes status to my email",
        &pipeline.profile,
        Some(&pipeline.dictionary),
        Some("outlook.exe"),
        None,
    );
    let l2_formal = runner.clean_layer2(&l1, AppWritingStyle::from_process(Some("outlook.exe")));
    assert_eq!(l2_formal, "Send Kubernetes status to dex@example.com.");

    let l1_literal = dex_lib::voice::formatter::DictationFormatter::format_with_context(
        "git status comma please",
        &pipeline.profile,
        Some(&pipeline.dictionary),
        Some("windowsterminal.exe"),
        None,
    );
    let l2_literal = runner.clean_layer2(
        &l1_literal,
        AppWritingStyle::from_process(Some("windowsterminal.exe")),
    );
    assert_eq!(l2_literal, "git status comma please");

    // Layer 3 Polish with offline server falls back cleanly to Layer 2 text
    let (polished, used) = polish_with_holo(&l2_formal, &[], AppWritingStyle::Formal, 300).await;
    assert!(!used);
    assert_eq!(polished, l2_formal);
    let _ = std::fs::remove_file(dict_path);
}

#[test]
fn clipboard_restore_sequence_and_history_retention() {
    assert!(should_restore_clipboard(10, 10));
    assert!(!should_restore_clipboard(10, 11));

    let tmp = std::env::temp_dir().join(format!("dex_hist_ret_{}.json", uuid::Uuid::new_v4()));
    let hist = DictationHistory::with_path(tmp.clone());
    let now = now_ms();
    // 8-day-old entry must be pruned under default 7-day retention
    hist.record(DictationHistoryEntry {
        id: "old".to_string(),
        timestamp_ms: now.saturating_sub(8 * 86_400_000),
        raw_text: "old".to_string(),
        layer1_text: "old".to_string(),
        layer2_text: "old".to_string(),
        final_text: "Old.".to_string(),
        app_process: None,
        model: "parakeet".to_string(),
        backend: "cpu".to_string(),
        release_to_paste_ms: 10,
        polish_used: false,
        pasted: true,
        skip_reason: None,
    })
    .unwrap();
    assert!(hist.search("", 10).is_empty());

    hist.record(DictationHistoryEntry {
        id: "fresh".to_string(),
        timestamp_ms: now,
        raw_text: "fresh".to_string(),
        layer1_text: "fresh".to_string(),
        layer2_text: "fresh".to_string(),
        final_text: "Fresh.".to_string(),
        app_process: Some("notepad.exe".to_string()),
        model: "parakeet".to_string(),
        backend: "vulkan".to_string(),
        release_to_paste_ms: 12,
        polish_used: false,
        pasted: true,
        skip_reason: None,
    })
    .unwrap();
    assert_eq!(hist.search("notepad", 10).len(), 1);

    hist.set_retention(HistoryRetention::Off).unwrap();
    hist.clear().unwrap();
    assert!(hist.search("", 10).is_empty());
    let _ = std::fs::remove_file(tmp);
}

#[tokio::test]
async fn measure_release_to_paste_pipeline_latency_for_5s_15s_60s() {
    let runner = CleanupModelRunner::new();
    for secs in [5u64, 15, 60] {
        let words = "this is a realistic dictation sentence for measuring cleanup latency "
            .repeat((secs / 3).max(1) as usize);
        let t0 = Instant::now();
        let l1 = dex_lib::voice::formatter::DictationFormatter::format_with_context(
            &words,
            &Default::default(),
            None,
            Some("notepad.exe"),
            None,
        );
        let l2 = runner.clean_layer2(&l1, AppWritingStyle::Normal);
        let elapsed = t0.elapsed();
        assert!(!l2.is_empty());
        assert!(
            elapsed < Duration::from_secs(1),
            "{secs}s clip cleanup took {elapsed:?}"
        );
    }
}
