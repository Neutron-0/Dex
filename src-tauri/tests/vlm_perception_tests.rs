//! Automated Test Suite for Phase 6: Dual-Path VLM Perception Engine

use dex_lib::native::vlm_perception::VlmPerceptionEngine;
use dex_lib::tools::vlm::{VlmDescribeScreenTool, VlmVisualGroundTool};
use dex_lib::tools::Tool;
use serde_json::json;

#[tokio::test]
async fn test_vlm_perception_engine_grounding_lifecycle() {
    let engine = VlmPerceptionEngine::new();

    // 1. Ground generic element
    let grounded = engine.ground_element("search input").await.unwrap();
    assert!(grounded.screen_x >= 0);
    assert!(grounded.screen_y >= 0);
    assert!(grounded.confidence >= 0.5);

    // 2. Describe screen
    let summary = engine.describe_screen().await;
    assert!(!summary.high_level_description.is_empty());
    assert!(!summary.suggested_actions.is_empty());
}

#[tokio::test]
async fn test_vlm_tools_execution() {
    let ground_tool = VlmVisualGroundTool;
    let ground_res = ground_tool.execute(json!({
        "target_description": "the primary action button"
    })).await.unwrap();

    let full_data = ground_res.full_data.as_ref().unwrap();
    assert!(full_data.get("screen_x").is_some());
    assert!(full_data.get("screen_y").is_some());

    let describe_tool = VlmDescribeScreenTool;
    let describe_res = describe_tool.execute(json!({})).await.unwrap();
    let desc_full = describe_res.full_data.as_ref().unwrap();
    assert!(desc_full.get("description").is_some());
}
