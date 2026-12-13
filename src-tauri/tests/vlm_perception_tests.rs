//! Automated Test Suite for Phase 6: Dual-Path VLM Perception Engine

use dex_lib::native::vlm_perception::VlmPerceptionEngine;
use dex_lib::tools::vlm::{VlmDescribeScreenTool, VlmVisualGroundTool};
use dex_lib::tools::Tool;
use serde_json::json;

#[tokio::test]
async fn test_vlm_perception_engine_grounding_lifecycle() {
    let engine = VlmPerceptionEngine::new();

    // 1. Ground generic element: either a real match at >=0.60 confidence,
    // or an explicit not-grounded refusal. The old window-center fallback
    // (confidence 0.50) must never come back.
    match engine.ground_element("search input").await {
        Ok(grounded) => {
            assert!(grounded.screen_x >= 0);
            assert!(grounded.screen_y >= 0);
            assert!(grounded.confidence >= 0.60, "confidence {} below grounding floor", grounded.confidence);
        }
        Err(e) => {
            assert!(e.contains("not grounded"), "unexpected error: {e}");
        }
    }

    // 2. Describe screen
    let summary = engine.describe_screen().await;
    assert!(!summary.high_level_description.is_empty());
    assert!(!summary.suggested_actions.is_empty());
}

#[tokio::test]
async fn test_vlm_tools_execution() {
    let ground_tool = VlmVisualGroundTool;
    // Not-grounded is a legitimate outcome and must surface as an error the
    // caller can act on, not coordinates to click.
    match ground_tool.execute(json!({
        "target_description": "the primary action button"
    })).await {
        Ok(ground_res) => {
            let full_data = ground_res.full_data.as_ref().unwrap();
            assert!(full_data.get("screen_x").is_some());
            assert!(full_data.get("confidence").and_then(|c| c.as_f64()).unwrap_or(0.0) >= 0.60);
        }
        Err(e) => {
            assert!(e.to_string().contains("not grounded"), "unexpected error: {e}");
        }
    }

    let describe_tool = VlmDescribeScreenTool;
    let describe_res = describe_tool.execute(json!({})).await.unwrap();
    let desc_full = describe_res.full_data.as_ref().unwrap();
    assert!(desc_full.get("description").is_some());
}
