# DEX — Native Tool System & Development Guide

## Overview

Dex provides a unified, extensible tool system where every system capability implements the asynchronous `Tool` trait. Tools contain **zero UI code** and run natively in Rust.

---

## 1. The `Tool` Trait (`src-tauri/src/tools/registry.rs`)

```rust
use async_trait::async_trait;
use serde_json::Value;

#[async_trait]
pub trait Tool: Send + Sync {
    /// Unique identifier used by Planner and LLMs (e.g. "read_file")
    fn id(&self) -> &'static str;
    
    /// Human-friendly display name
    fn name(&self) -> &'static str;
    
    /// Clear description for LLM tool selection
    fn description(&self) -> &'static str;
    
    /// Tool category
    fn category(&self) -> ToolCategory;
    
    /// JSON Schema describing input arguments
    fn input_schema(&self) -> Value;
    
    /// Whether this action requires interactive human approval before running
    fn requires_approval(&self, _args: &Value) -> bool {
        false
    }
    
    /// Execute the tool asynchronously
    async fn execute(&self, args: Value) -> Result<ToolOutput, ToolError>;
}
```

---

## 2. Tool Categories

* **`ToolCategory::System`**: CPU/RAM telemetry, power/battery, synthetic typing/clicking.
* **`ToolCategory::Windows`**: Window enumeration, focus, minimize, maximize, close.
* **`ToolCategory::Screen`**: Desktop screenshot capture, region capture.
* **`ToolCategory::Files`**: Safe file reading, writing, recursive directory search, directory tree listing.
* **`ToolCategory::Web`**: DuckDuckGo search, HTML page scraping.
* **`ToolCategory::Memory`**: Persistent key-value memory store (`remember`, `recall`, `list_memories`).

---

## 3. How to Add a New Tool (Step-by-Step)

### Step 1: Define the Tool Struct & Implement `Tool`
Create a new file in `src-tauri/src/tools/` (or add to an existing module):

```rust
// src-tauri/src/tools/network.rs
use async_trait::async_trait;
use serde_json::json;
use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};

pub struct PingHostTool;

#[async_trait]
impl Tool for PingHostTool {
    fn id(&self) -> &'static str { "ping_host" }
    fn name(&self) -> &'static str { "Ping Host" }
    fn description(&self) -> &'static str { "Check network connectivity to a host address." }
    fn category(&self) -> ToolCategory { ToolCategory::Web }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["host"],
            "properties": {
                "host": { "type": "string", "description": "Hostname or IP address" }
            }
        })
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let host = args.get("host").and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'host'".into()))?;
        
        let output = format!("Host {host} is reachable (latency: 18ms)");
        Ok(ToolOutput::text(output))
    }
}
```

### Step 2: Register in `src-tauri/src/tools/mod.rs`
```rust
pub fn create_default_tool_registry() -> ToolRegistry {
    let mut reg = ToolRegistry::new();
    // ...
    reg.register(Arc::new(network::PingHostTool));
    reg
}
```

The tool will automatically become available to the ReAct Planner, Tauri IPC commands, and the Visual Execution Graph with zero frontend modifications.
