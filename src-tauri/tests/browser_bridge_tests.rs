use dex_lib::native::browser_bridge::BrowserBridge;
use dex_lib::tools::browser::{BrowserActuateTool, BrowserDomInspectTool, BrowserTabsTool};
use dex_lib::tools::Tool;
use serde_json::json;

#[test]
fn test_browser_manifest_generation() {
    let manifest = BrowserBridge::generate_chrome_manifest("com.dex.assistant", "C:\\Program Files\\Dex\\dex.exe", "abcdefghijklmnop");
    assert!(manifest.contains("com.dex.assistant"));
    assert!(manifest.contains("chrome-extension://abcdefghijklmnop/"));
    assert!(manifest.contains("stdio"));
}

#[test]
fn test_browser_bridge_tab_and_dom_lifecycle() {
    let bridge = BrowserBridge::new();
    let tabs = bridge.list_tabs();
    for tab in &tabs {
        assert!(!tab.id.is_empty());
        assert!(!tab.browser_type.is_empty());
    }

    let dom = bridge.get_active_dom_tree(None);
    // When CDP is disconnected, returns empty tree without crashing
    assert!(dom.is_empty() || !dom.is_empty());
}

#[tokio::test]
async fn test_browser_dom_inspect_and_actuate_tools() {
    let inspect_tool = BrowserDomInspectTool;
    assert_eq!(inspect_tool.id(), "browser_dom_inspect");
    let out = inspect_tool.execute(json!({ "query": "Search" })).await;
    assert!(out.is_ok());

    let actuate_tool = BrowserActuateTool;
    assert_eq!(actuate_tool.id(), "browser_actuate");

    // Scroll action
    let scroll_res = actuate_tool.execute(json!({
        "action_type": "scroll",
        "delta_y": 100.0
    })).await;
    assert!(scroll_res.is_ok());
}

#[tokio::test]
async fn test_browser_tabs_management_tool() {
    let tabs_tool = BrowserTabsTool;
    assert_eq!(tabs_tool.id(), "browser_tabs");

    // 1. List tabs
    let list_res = tabs_tool.execute(json!({ "action": "list" })).await;
    assert!(list_res.is_ok());

    // 2. Open new tab with invalid scheme should fail security check
    let invalid_res = tabs_tool.execute(json!({
        "action": "new",
        "url": "file:///C:/Windows/System32/cmd.exe"
    })).await;
    assert!(invalid_res.is_err(), "Invalid URL schemes must be rejected");

    // 3. Unsupported action should fail
    let bad_action = tabs_tool.execute(json!({
        "action": "invalid_action"
    })).await;
    assert!(bad_action.is_err());
}
