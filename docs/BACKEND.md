# DEX — Rust Backend & Execution Engine

## Overview

The Dex backend is written in **Rust** (2021 edition) and acts as the **authoritative execution coordinator**, operating-system automation interface, and native tool provider.

---

## 1. Module Hierarchy (`src-tauri/src/`)

```text
src-tauri/src/
├── main.rs                  # Native application entrypoint
├── lib.rs                   # Tauri setup, command registration & event bridge
├── engine/                  # Core Execution Runtime
│   ├── state.rs             # Execution domain entities & plan versioning
│   ├── events.rs            # Strongly typed ExecutionEvent enum
│   ├── planner.rs           # Multi-step ReAct intent planner & replanner
│   ├── executor.rs          # Asynchronous step runner & tool dispatcher
│   └── runtime.rs           # Master ExecutionRuntime coordinator
├── tools/                   # Unified Native Tool Catalog
│   ├── registry.rs          # Tool trait & dynamic ToolRegistry
│   ├── system.rs            # Win32 telemetry & window tools
│   ├── screen.rs            # Desktop screenshot tools
│   ├── files.rs             # Filesystem exploration & editing tools
│   ├── web.rs               # DuckDuckGo search & URL fetch tools
│   └── memory.rs            # Persistent key-value memory tools
├── native/                  # Low-Level Windows Integrations
│   ├── win32.rs             # EnumWindows, SendInput, power status
│   ├── screen_capture.rs    # GDI screen capture & PNG encoder
│   ├── files.rs             # Recursive filesystem search & directory walker
│   ├── web.rs               # Reqwest client & HTML cleaner
│   ├── memory.rs            # JSON file persistence
│   └── os.rs                # Windows registry auto-start
├── commands/                # Tauri Invocable Command Handlers
│   ├── execution.rs         # Execution lifecycle commands
│   ├── settings.rs          # Settings load/save commands
│   └── system.rs            # Win32 metrics & window commands
└── state/                   # Application State Persistence
    └── settings.rs          # AppSettings schema & Confy storage
```

---

## 2. Execution Runtime Core (`src-tauri/src/engine/runtime.rs`)

The `ExecutionRuntime` manages the complete lifecycle of active runs:
1. Receives goal $\rightarrow$ Emits `ExecutionStarted`.
2. Invokes `Planner` $\rightarrow$ Emits `PlanCreated`.
3. Iterates over steps in a background Tokio task:
   - Sets step to `Executing` $\rightarrow$ Emits `StepStarted`.
   - Checks for approval gates (`WaitingApproval`).
   - Invokes tool in `ToolRegistry` $\rightarrow$ Emits `ToolCalled` and `ToolCompleted`.
   - If step fails $\rightarrow$ Triggers `Planner::replan` and emits `PlanUpdated`.
4. Finalizes run $\rightarrow$ Emits `ExecutionCompleted` with synthesis and archives into `ExecutionHistory`.
