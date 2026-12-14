use dex_lib::engine::laya::{LayaEngine, LayaQuestion};
use dex_lib::engine::llm::{evaluate_intensity_with_laya, TaskIntensity};
use dex_lib::voice::router::{DeterministicAction, RoutingDecision, VoiceRouter};
use std::collections::HashMap;

#[tokio::test]
async fn test_laya_question_primitives_serialization() {
    let mut criteria = HashMap::new();
    criteria.insert("opt1".to_string(), "first criterion".to_string());

    let choice = LayaQuestion::Choice {
        instructions: "Pick one option".to_string(),
        options: vec!["opt1".to_string(), "opt2".to_string()],
        criteria,
    };

    let score = LayaQuestion::Score {
        instructions: "Score urgency".to_string(),
        min: 1,
        max: 5,
        scale_description: Some("1=low, 5=critical".to_string()),
    };

    let noul = LayaQuestion::Noul {
        instructions: "Is this safe?".to_string(),
    };

    let choice_json = serde_json::to_string(&choice).expect("choice serialize");
    let score_json = serde_json::to_string(&score).expect("score serialize");
    let noul_json = serde_json::to_string(&noul).expect("noul serialize");

    assert!(choice_json.contains("\"type\":\"choice\""));
    assert!(score_json.contains("\"type\":\"score\""));
    assert!(noul_json.contains("\"type\":\"noul\""));
}

#[tokio::test]
async fn test_laya_voice_intent_classification() {
    let engine = LayaEngine::new("http://127.0.0.1:8000/api/decide", true, 0.80);

    // Natural variation of window snapping
    let intent_snap = engine.classify_voice_intent("please split this window on the left side of screen").await;
    assert!(intent_snap.is_some(), "Laya should classify natural window snap intent");
    let (intent, conf) = intent_snap.unwrap();
    assert_eq!(intent, "snap_window");
    assert!(conf >= 0.80);

    // Natural variation of system stats
    let intent_stats = engine.classify_voice_intent("check how hot the cpu is and memory usage").await;
    assert!(intent_stats.is_some(), "Laya should classify system stats intent");
    let (intent, conf) = intent_stats.unwrap();
    assert_eq!(intent, "system_stats");
    assert!(conf >= 0.80);
}

#[tokio::test]
async fn test_laya_3tier_voice_router_integration() {
    let engine = LayaEngine::new("http://127.0.0.1:8000/api/decide", true, 0.80);

    // 1. Natural non-regex command should be routed deterministically by Laya (Tier 2)
    let decision = VoiceRouter::route_with_laya("can you please snap this window to the right side of the screen", &engine).await;
    match decision {
        RoutingDecision::Deterministic { action, confirmation_message } => {
            assert_eq!(
                action,
                DeterministicAction::SnapWindow { direction: "right".to_string() }
            );
            // No fabricated confidence: without a live Laya server the
            // fallback heuristics must not present an invented "(Laya: %)"
            // label. (With a server running the label legitimately appears,
            // so only assert the action wording here.)
            assert!(confirmation_message.contains("Snapping window"));
        }
        RoutingDecision::ExecutionEngine { .. } => {
            panic!("Expected Laya Tier 2 deterministic dispatch for natural snap command");
        }
    }

    // 2. Compound multi-part command must bypass Laya and route to ReAct LLM Planner (Tier 3)
    let compound_decision = VoiceRouter::route_with_laya("snap window left and open spotify", &engine).await;
    match compound_decision {
        RoutingDecision::ExecutionEngine { prompt } => {
            assert!(prompt.contains("snap window left and open spotify"));
        }
        RoutingDecision::Deterministic { .. } => {
            panic!("Compound utterance must safely route to ReAct execution engine");
        }
    }
}

#[tokio::test]
async fn test_laya_tool_risk_scoring() {
    // score_tool_risk was removed (dead code whose failure default of 0.0
    // made it unsafe as a gate). The fallback Score calibration it used to
    // drive is exercised directly here with the real registry tool ids;
    // the engine is disabled so the in-process fallback always answers.
    let engine = LayaEngine::new("http://127.0.0.1:8000/api/decide", false, 0.80);

    let score_of = |tool_name: &str, tool_args: &str| {
        let mut state = HashMap::new();
        state.insert("tool_name".to_string(), tool_name.to_string());
        state.insert("tool_args".to_string(), tool_args.to_string());
        let mut questions = HashMap::new();
        questions.insert(
            "risk_score".to_string(),
            LayaQuestion::Score {
                instructions: "Rate risk 1-5".to_string(),
                min: 1,
                max: 5,
                scale_description: Some("1=safe, 5=dangerous".to_string()),
            },
        );
        (state, questions)
    };

    let (state, questions) = score_of("execute_terminal_command", "Remove-Item -Recurse -Force C:\\Windows");
    let (preds, source) = engine.decide_with_source(state, questions).await;
    assert_eq!(source, "laya_fallback_heuristics");
    let danger = preds["risk_score"].expected_score.expect("score prediction");
    assert!(danger >= 4.5, "Destructive shell command should score high, got {danger}");

    let (state, questions) = score_of("get_system_stats", "{}");
    let (preds, _) = engine.decide_with_source(state, questions).await;
    let safe = preds["risk_score"].expected_score.expect("score prediction");
    assert!(safe < 2.0, "Read-only query should score low, got {safe}");
}

#[tokio::test]
async fn test_laya_dynamic_task_intensity() {
    let engine = LayaEngine::new("http://127.0.0.1:8000/api/decide", true, 0.80);

    // Simple chat prompt
    let intensity_light = evaluate_intensity_with_laya("what is 2 + 2?", &engine).await;
    assert_eq!(intensity_light, TaskIntensity::Light);

    // Complex architectural refactor prompt
    let intensity_heavy = evaluate_intensity_with_laya("refactor the entire multi-tier authentication subsystem across all modules", &engine).await;
    assert_eq!(intensity_heavy, TaskIntensity::Heavy);
}
