//! Automated Test Suite for Phase 4 Voice Assistant & Deterministic Router

use dex_lib::engine::ExecutionRuntime;
use dex_lib::voice::router::{DeterministicAction, RoutingDecision, VoiceRouter};
use dex_lib::voice::VoicePipeline;
use std::sync::Arc;
use std::time::Instant;

#[test]
fn test_deterministic_open_app() {
    // 1. Direct open
    let r1 = VoiceRouter::route("Open VS Code");
    assert_eq!(
        r1,
        RoutingDecision::Deterministic {
            action: DeterministicAction::OpenApp {
                app_name: "Visual Studio Code".to_string(),
            },
            confirmation_message: "Opening Visual Studio Code.".to_string(),
        }
    );

    // 2. Courtesy prefixes
    let r2 = VoiceRouter::route("Please open Notepad");
    assert_eq!(
        r2,
        RoutingDecision::Deterministic {
            action: DeterministicAction::OpenApp {
                app_name: "Notepad".to_string(),
            },
            confirmation_message: "Opening Notepad.".to_string(),
        }
    );

    let r3 = VoiceRouter::route("Hey Dex, can you launch Chrome?");
    assert_eq!(
        r3,
        RoutingDecision::Deterministic {
            action: DeterministicAction::OpenApp {
                app_name: "Google Chrome".to_string(),
            },
            confirmation_message: "Opening Google Chrome.".to_string(),
        }
    );
}

#[test]
fn test_deterministic_close_app() {
    let r1 = VoiceRouter::route("Close Spotify");
    assert_eq!(
        r1,
        RoutingDecision::Deterministic {
            action: DeterministicAction::CloseApp {
                app_name: "Spotify".to_string(),
            },
            confirmation_message: "Closing Spotify.".to_string(),
        }
    );

    let r2 = VoiceRouter::route("please quit Discord");
    assert_eq!(
        r2,
        RoutingDecision::Deterministic {
            action: DeterministicAction::CloseApp {
                app_name: "Discord".to_string(),
            },
            confirmation_message: "Closing Discord.".to_string(),
        }
    );
}

#[test]
fn test_deterministic_system_stats() {
    let r1 = VoiceRouter::route("System stats");
    assert!(matches!(r1, RoutingDecision::Deterministic { action: DeterministicAction::GetSystemStats, .. }));

    let r2 = VoiceRouter::route("what is my cpu usage");
    assert!(matches!(r2, RoutingDecision::Deterministic { action: DeterministicAction::GetSystemStats, .. }));
}

#[test]
fn test_deterministic_screenshot_and_windows() {
    let r1 = VoiceRouter::route("Take a screenshot");
    assert!(matches!(r1, RoutingDecision::Deterministic { action: DeterministicAction::TakeScreenshot, .. }));

    let r2 = VoiceRouter::route("List open windows");
    assert!(matches!(r2, RoutingDecision::Deterministic { action: DeterministicAction::ListWindows, .. }));
}

#[test]
fn test_deterministic_cancel() {
    let r1 = VoiceRouter::route("Cancel");
    assert!(matches!(r1, RoutingDecision::Deterministic { action: DeterministicAction::Cancel, .. }));

    let r2 = VoiceRouter::route("stop");
    assert!(matches!(r2, RoutingDecision::Deterministic { action: DeterministicAction::Cancel, .. }));
}

#[test]
fn test_deterministic_som_numbers_and_controls() {
    // 1. Show numbers
    let r1 = VoiceRouter::route("Show numbers");
    assert!(matches!(r1, RoutingDecision::Deterministic { action: DeterministicAction::ShowSomNumbers, .. }));

    // 2. Click number
    let r2 = VoiceRouter::route("Click 14");
    assert_eq!(
        r2,
        RoutingDecision::Deterministic {
            action: DeterministicAction::ClickSomNumber { number: 14 },
            confirmation_message: "Clicking #14.".to_string(),
        }
    );

    let r3 = VoiceRouter::route("click number 7");
    assert_eq!(
        r3,
        RoutingDecision::Deterministic {
            action: DeterministicAction::ClickSomNumber { number: 7 },
            confirmation_message: "Clicking #7.".to_string(),
        }
    );

    // 3. Window Snapping
    let r4 = VoiceRouter::route("snap left");
    assert_eq!(
        r4,
        RoutingDecision::Deterministic {
            action: DeterministicAction::SnapWindow { direction: "left".to_string() },
            confirmation_message: "Snapping window left.".to_string(),
        }
    );

    // 4. Hardware Controls
    let r5 = VoiceRouter::route("mute audio");
    assert!(matches!(r5, RoutingDecision::Deterministic { action: DeterministicAction::ControlHardware { .. }, .. }));

    // 5. Voice Text Edit
    let r6 = VoiceRouter::route("select all");
    assert!(matches!(r6, RoutingDecision::Deterministic { action: DeterministicAction::VoiceTextEdit { .. }, .. }));
}

#[test]
fn test_compound_and_conditional_fallback_to_execution_engine() {
    // Compound commands MUST NOT partially execute
    let r1 = VoiceRouter::route("Open VS Code and tell me what changed");
    assert_eq!(
        r1,
        RoutingDecision::ExecutionEngine {
            prompt: "Open VS Code and tell me what changed".to_string(),
        }
    );

    let r2 = VoiceRouter::route("Close Spotify but keep Chrome open");
    assert_eq!(
        r2,
        RoutingDecision::ExecutionEngine {
            prompt: "Close Spotify but keep Chrome open".to_string(),
        }
    );
}

#[test]
fn test_meta_questions_fallback_to_execution_engine() {
    // Conversational questions must not trigger side effects
    let r1 = VoiceRouter::route("Why did you close Spotify?");
    assert_eq!(
        r1,
        RoutingDecision::ExecutionEngine {
            prompt: "Why did you close Spotify?".to_string(),
        }
    );

    let r2 = VoiceRouter::route("How do I take a screenshot?");
    assert_eq!(
        r2,
        RoutingDecision::ExecutionEngine {
            prompt: "How do I take a screenshot?".to_string(),
        }
    );
}

#[test]
fn test_complex_and_ambiguous_assistant_fallback() {
    let r1 = VoiceRouter::route("Summarize the build errors and fix them");
    assert_eq!(
        r1,
        RoutingDecision::ExecutionEngine {
            prompt: "Summarize the build errors and fix them".to_string(),
        }
    );

    let r2 = VoiceRouter::route("What is the weather in Tokyo?");
    assert_eq!(
        r2,
        RoutingDecision::ExecutionEngine {
            prompt: "What is the weather in Tokyo?".to_string(),
        }
    );
}

#[test]
fn test_router_performance_benchmark() {
    let start = Instant::now();
    for _ in 0..1000 {
        let _ = VoiceRouter::route("Hey Dex, please open Visual Studio Code");
        let _ = VoiceRouter::route("Take a screenshot");
        let _ = VoiceRouter::route("Open VS Code and summarize the latest git diff");
    }
    let elapsed = start.elapsed();
    let avg_per_route = elapsed.as_nanos() / 3000;

    // Must be well under 200ms (typically < 10 microseconds)
    assert!(avg_per_route < 1_000_000, "Router latency too high: {} ns", avg_per_route);
}

#[tokio::test]
async fn test_pipeline_assistant_deterministic_dispatch() {
    struct MockAsr;
    impl dex_lib::voice::AsrEngine for MockAsr {
        fn name(&self) -> &'static str { "mock" }
        fn capabilities(&self) -> dex_lib::voice::AsrCapabilities {
            dex_lib::voice::AsrCapabilities {
                supports_streaming: false,
                supports_vocabulary_bias: false,
                supports_language_detection: false,
                supports_gpu: false,
                supports_cancellation: true,
            }
        }
        fn transcribe(&self, _audio: &[f32], _opts: &dex_lib::voice::AsrOptions) -> Result<dex_lib::voice::Transcript, String> {
            Ok(dex_lib::voice::Transcript {
                text: "system stats".to_string(),
                confidence: Some(0.99),
                duration: std::time::Duration::from_millis(100),
                language: Some("en".to_string()),
            })
        }
        fn cancel(&self) {}
        fn warmup(&self) -> Result<(), String> { Ok(()) }
    }

    let (mut pipeline, _rx) = VoicePipeline::new(Arc::new(MockAsr), -45.0, 600);
    let runtime = Arc::new(ExecutionRuntime::new());
    pipeline.set_runtime(runtime);

    let res = pipeline.execute_deterministic_action(DeterministicAction::GetSystemStats).await;
    assert!(res.is_ok());
    let output = res.unwrap();
    assert!(output.contains("CPU is at") || output.contains("System stats") || output.contains("CPU"));
}

#[test]
fn test_deterministic_spotify_and_media() {
    // 1. Natural courtesy stripping with trailing phrases
    let r1 = VoiceRouter::route("can you open spotify for me");
    assert_eq!(
        r1,
        RoutingDecision::Deterministic {
            action: DeterministicAction::OpenApp {
                app_name: "Spotify".to_string(),
            },
            confirmation_message: "Opening Spotify.".to_string(),
        }
    );

    // 2. Direct media playback controls
    let r2 = VoiceRouter::route("play the song");
    assert_eq!(
        r2,
        RoutingDecision::Deterministic {
            action: DeterministicAction::ControlHardware {
                setting: "volume".to_string(),
                action: "media_play_pause".to_string(),
                value: None,
            },
            confirmation_message: "Toggled media playback.".to_string(),
        }
    );

    let r3 = VoiceRouter::route("pause music");
    assert_eq!(
        r3,
        RoutingDecision::Deterministic {
            action: DeterministicAction::ControlHardware {
                setting: "volume".to_string(),
                action: "media_play_pause".to_string(),
                value: None,
            },
            confirmation_message: "Toggled media playback.".to_string(),
        }
    );

    let r4 = VoiceRouter::route("next song");
    assert_eq!(
        r4,
        RoutingDecision::Deterministic {
            action: DeterministicAction::ControlHardware {
                setting: "volume".to_string(),
                action: "media_next".to_string(),
                value: None,
            },
            confirmation_message: "Next track.".to_string(),
        }
    );
}

#[test]
fn test_instruction_vs_question_classification() {
    // Instructions
    assert!(VoiceRouter::is_instruction("open Spotify"));
    assert!(VoiceRouter::is_instruction("can you open spotify for me"));
    assert!(VoiceRouter::is_instruction("play the song"));
    assert!(VoiceRouter::is_instruction("pause"));
    assert!(VoiceRouter::is_instruction("lock my PC"));
    assert!(VoiceRouter::is_instruction("take a screenshot"));
    assert!(VoiceRouter::is_instruction("turn volume up"));
    assert!(VoiceRouter::is_instruction("snap window left"));

    // Questions / Conversational
    assert!(!VoiceRouter::is_instruction("what is my cpu temp?"));
    assert!(!VoiceRouter::is_instruction("what is the capital of France?"));
    assert!(!VoiceRouter::is_instruction("who was Albert Einstein?"));
    assert!(!VoiceRouter::is_instruction("why is the sky blue?"));
    assert!(!VoiceRouter::is_instruction("how does photosynthesis work?"));
    assert!(!VoiceRouter::is_instruction("explain quantum computing"));
}

#[test]
fn test_model_routing_policy() {
    use dex_lib::engine::llm::{contains_explicit_heavy_model_request, LlmClient, TaskIntensity};

    // 1. Explicit heavy request detector
    assert!(contains_explicit_heavy_model_request("use llama to write this script"));
    assert!(contains_explicit_heavy_model_request("use versatile model for deep analysis"));
    assert!(contains_explicit_heavy_model_request("switch to llama and think deeply"));
    assert!(contains_explicit_heavy_model_request("think with llama 70b"));
    assert!(!contains_explicit_heavy_model_request("open spotify"));
    assert!(!contains_explicit_heavy_model_request("what is the weather today?"));
    assert!(!contains_explicit_heavy_model_request("play the song"));

    // 2. Client default model resolution for Groq
    let client = LlmClient::new("grok".to_string(), "".to_string(), "gsk_test".to_string(), "".to_string());
    assert_eq!(client.resolve_model_for_intensity(TaskIntensity::Light), "llama-3.3-70b-versatile");
    assert_eq!(client.resolve_model_for_intensity(TaskIntensity::Heavy), "llama-3.3-70b-versatile");
}
