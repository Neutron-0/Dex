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
    assert!(!tabs.is_empty());
    assert_eq!(tabs[0].title, "Google Search");

    let dom = bridge.get_active_dom_tree(None);
    assert!(!dom.is_empty());
    assert!(dom.iter().any(|n| n.tag_name == "textarea"));

    let search_filtered = bridge.get_active_dom_tree(Some("textarea"));
    assert_eq!(search_filtered.len(), 1);
    assert_eq!(search_filtered[0].tag_name, "textarea");
}

#[tokio::test]
async fn test_browser_dom_inspect_and_actuate_tools() {
    let inspect_tool = BrowserDomInspectTool;
    let out = inspect_tool.execute(json!({ "query": "Search" })).await.unwrap();
    let full = out.full_data.as_ref().unwrap();
    let count = full.get("node_count").and_then(|v| v.as_u64()).unwrap();
    assert!(count >= 1);

    let actuate_tool = BrowserActuateTool;
    let click_res = actuate_tool.execute(json!({
        "action_type": "click",
        "selector": "textarea[name='q']"
    })).await.unwrap();
    let click_full = click_res.full_data.as_ref().unwrap();
    assert_eq!(click_full.get("success").and_then(|v| v.as_bool()), Some(true));

    let type_res = actuate_tool.execute(json!({
        "action_type": "type",
        "selector": "textarea[name='q']",
        "text": "Dex autonomous desktop agent"
    })).await.unwrap();
    let type_full = type_res.full_data.as_ref().unwrap();
    assert_eq!(type_full.get("success").and_then(|v| v.as_bool()), Some(true));
}

#[tokio::test]
async fn test_browser_tabs_management_tool() {
    let tabs_tool = BrowserTabsTool;

    // 1. List tabs
    let list_res = tabs_tool.execute(json!({ "action": "list" })).await.unwrap();
    let list_full = list_res.full_data.as_ref().unwrap();
    let initial_count = list_full.get("tab_count").and_then(|v| v.as_u64()).unwrap();
    assert!(initial_count >= 2);

    // 2. Open new tab
    let new_res = tabs_tool.execute(json!({
        "action": "new",
        "url": "https://rust-lang.org"
    })).await.unwrap();
    let new_full = new_res.full_data.as_ref().unwrap();
    assert_eq!(new_full.get("success").and_then(|v| v.as_bool()), Some(true));

    // 3. Switch tab
    let switch_res = tabs_tool.execute(json!({
        "action": "switch",
        "tab_id": "tab_102"
    })).await.unwrap();
    let switch_full = switch_res.full_data.as_ref().unwrap();
    assert_eq!(switch_full.get("success").and_then(|v| v.as_bool()), Some(true));

    // 4. Close tab
    let close_res = tabs_tool.execute(json!({
        "action": "close",
        "tab_id": "tab_101"
    })).await.unwrap();
    let close_full = close_res.full_data.as_ref().unwrap();
    assert_eq!(close_full.get("success").and_then(|v| v.as_bool()), Some(true));
}
