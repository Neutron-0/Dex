//! Unit & Integration Tests for UIA, SOM, Windows, and Text Edit Tools

use dex_lib::tools::som::{ClickSomNumberTool, ShowSomNumbersTool};
use dex_lib::tools::text_edit::VoiceTextEditTool;
use dex_lib::tools::uia::{DumpWindowAccessibilityTreeTool, FindUiElementTool};
use dex_lib::tools::windows::{ControlHardwareSettingTool, SnapWindowTool};
use dex_lib::tools::Tool;
use serde_json::json;

#[tokio::test]
async fn test_som_tools_lifecycle() {
    let show_tool = ShowSomNumbersTool;
    assert_eq!(show_tool.id(), "show_som_numbers");

    let res = show_tool.execute(json!({})).await;
    assert!(res.is_ok(), "Show SOM numbers should execute cleanly: {:?}", res.err());

    let output = res.unwrap();
    assert!(output.summary.contains("Set-of-Mark numbered badges"));

    let click_tool = ClickSomNumberTool;
    assert_eq!(click_tool.id(), "click_som_number");

    // Click invalid badge -> should return descriptive error
    let click_res = click_tool.execute(json!({ "badge_number": 9999 })).await;
    assert!(click_res.is_err(), "Non-existent badge should return error");
}

#[tokio::test]
async fn test_uia_tools_inspection() {
    let dump_tool = DumpWindowAccessibilityTreeTool;
    assert_eq!(dump_tool.id(), "dump_window_accessibility_tree");

    let res = dump_tool.execute(json!({})).await;
    assert!(res.is_ok(), "Dump accessibility tree should succeed");

    let find_tool = FindUiElementTool;
    assert_eq!(find_tool.id(), "find_ui_element");

    let find_res = find_tool.execute(json!({ "query": "Window" })).await;
    assert!(find_res.is_ok());
}

#[tokio::test]
async fn test_snap_window_and_hardware_tools() {
    let snap_tool = SnapWindowTool;
    assert_eq!(snap_tool.id(), "snap_window");

    // Headless CI sessions may report no foreground window at all. Snapping
    // then fails (correctly) instead of pretending success; only assert that
    // the tool either actuated a real window or failed with that reason.
    if let Err(e) = snap_tool.execute(json!({ "position": "restore" })).await {
        assert!(
            format!("{e:?}").contains("No foreground window"),
            "unexpected snap error: {e:?}"
        );
    }

    let hw_tool = ControlHardwareSettingTool;
    assert_eq!(hw_tool.id(), "control_hardware_setting");

    let hw_res = hw_tool.execute(json!({ "action": "volume_mute" })).await;
    assert!(hw_res.is_ok(), "Volume mute toggle should succeed");
}

#[tokio::test]
async fn test_voice_text_edit_tool() {
    let edit_tool = VoiceTextEditTool;
    assert_eq!(edit_tool.id(), "voice_text_edit");

    let res = edit_tool.execute(json!({ "operation": "go_to_end_of_line" })).await;
    assert!(res.is_ok(), "Go to end of line should execute cleanly");
}
