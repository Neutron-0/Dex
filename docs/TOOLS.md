# DEX — Native Tool System & Developer Guide

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Total Built-in Native Tools**: 15 Tools  
> **Tool Interface**: Asynchronous `Tool` Trait  

---

## 1. Native Tool Execution & Human-in-the-Loop Approval Decision Tree

```mermaid
flowchart TD
    Start["Planner Emits Step with tool_name & tool_args"] --> CheckRegistry{"Is Tool Registered in ToolRegistry?"}
    
    CheckRegistry -->|No| ToolNotFound["Fail Step: Unknown Tool Error"]
    CheckRegistry -->|Yes| QueryApproval{"Does Tool Require Approval?
(requires_approval(args))"}

    QueryApproval -->|Yes: Sensitive Action| GateApproval["Emit StepWaitingApproval
Render Approval Modal in Chat"]
    QueryApproval -->|No: Read-Only / Safe| ExecuteDirect["Invoke Tool Asynchronously
(tool.execute(args).await)"]

    GateApproval --> UserDecision{"User Approves via UI?"}
    UserDecision -->|Approved| ExecuteDirect
    UserDecision -->|Rejected / Cancelled| StepCancelled["Fail Step: Action Rejected by User"]

    ExecuteDirect --> ExecResult{"Execution Result?"}
    ExecResult -->|Ok(Output)| StepSuccess["Emit ToolCompleted
Update Graph Node to Green"]
    ExecResult -->|Err(Error)| StepFailed["Emit ToolFailed
Trigger ReAct Replanner"]
```

---

## 2. Built-in Native Tools Catalog

| Tool ID | Category | Requires Approval | Description |
|---|---|---|---|
| `get_system_stats` | System | No | Queries Win32 kernel metrics for CPU, RAM, and battery state. |
| `list_windows` | Windows | No | Enumerates all visible desktop top-level application windows. |
| `focus_window` | Windows | No | Brings an application window to the foreground by title or process ID. |
| `type_text` | System | Yes | Types simulated Unicode text into the active foreground window. |
| `take_screenshot` | Screen | No | Captures a high-resolution PNG screen buffer of the desktop. |
| `read_file` | Files | No | Reads text contents of a file on the local filesystem. |
| `write_file` | Files | Yes | Safely writes text content to a destination file on disk. |
| `list_directory` | Files | No | Lists files, directories, and sizes in a target path. |
| `search_files` | Files | No | Recursively searches directory trees for regex or glob patterns. |
| `web_search` | Web | No | Performs real-time web searches via DuckDuckGo API. |
| `fetch_url` | Web | No | Fetches remote web pages and converts HTML to clean Markdown. |
| `remember` | Memory | No | Stores a semantic key-value fact into SQLite memory store. |
| `recall` | Memory | No | Retrieves stored facts from semantic memory by key. |
| `list_memories` | Memory | No | Lists all semantic memories recorded across sessions. |
| `active_context` | Context | No | Returns active foreground window, Git branch, and repo state. |

---

## 3. How to Create a New Native Tool (Step-by-Step)

```mermaid
sequenceDiagram
    autonumber
    participant Dev as Developer
    participant ToolFile as src-tauri/src/tools/custom.rs
    participant Registry as src-tauri/src/tools/mod.rs
    participant Planner as ReAct Planner

    Dev->>ToolFile: 1. Define Struct & Implement async Tool trait
    Dev->>ToolFile: 2. Implement id(), name(), description(), input_schema()
    Dev->>ToolFile: 3. Define requires_approval(args) logic
    Dev->>ToolFile: 4. Implement execute(args).await
    Dev->>Registry: 5. Register in create_default_tool_registry()
    Dev->>Planner: 6. Tool is automatically exposed to LLM & Planner
```
