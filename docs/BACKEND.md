# DEX — Rust Backend & Execution Engine

> **Language**: Rust (2021 edition)  
> **Framework**: Tauri v2.11+  
> **Thread Runtime**: Tokio (Multi-Threaded Async Runtime)  
> **Persistence**: SQLite (`rusqlite` bundled)  

---

## 1. Rust Module Architecture & Threading Model

The Dex backend coordinates all asynchronous execution loops, system telemetry monitoring, background ASR streaming, and external agent log tailing across isolated Tokio tasks.

```mermaid
graph TD
    subgraph TauriAppBuilder ["Tauri Application Setup (lib.rs)"]
        Builder["tauri::Builder::default()"]
        Tray["System Tray Builder (Show / Hide / Quit)"]
        GlobalHotkeys["tauri-plugin-global-shortcut (F8 / F9)"]
        StateInjection["State Management Injection (.manage(...))"]
    end

    subgraph TokioTasks ["Background Tokio Async Tasks"]
        TaskExec["Task 1: ExecutionRuntime Event Bridge"]
        TaskBus["Task 2: ActivityBus Distribution Bridge"]
        TaskAgents["Task 3: External Agent Ticker (Every 3s)"]
        TaskVoice["Task 4: Voice Pipeline Silence Ticker (Every 100ms)"]
        TaskDownload["Task 5: Model Streaming Downloader (On-Demand)"]
    end

    subgraph StateObjects ["Managed Thread-Safe Subsystems (Arc<RwLock> / Arc<Mutex>)"]
        RuntimeState["ExecutionRuntime"]
        VoiceState["VoicePipelineHandle"]
        TimelineState["TimelineStore"]
        AgentState["AgentMonitor"]
        PrivacyState["PrivacyGate"]
        ModelState["ModelManager"]
        ContextState["ContextEngine"]
        ProactiveState["ProactiveEngine"]
        DBState["Database (SQLite)"]
    end

    Builder --> StateInjection
    Builder --> Tray
    Builder --> GlobalHotkeys

    StateInjection --> RuntimeState
    StateInjection --> VoiceState
    StateInjection --> TimelineState
    StateInjection --> AgentState
    StateInjection --> PrivacyState
    StateInjection --> ModelState
    StateInjection --> ContextState
    StateInjection --> ProactiveState
    StateInjection --> DBState

    RuntimeState -.-> TaskExec
    TimelineState -.-> TaskBus
    AgentState -.-> TaskAgents
    VoiceState -.-> TaskVoice
    ModelState -.-> TaskDownload
```

---

## 2. Execution Loop & Step Lifecycle Sequence

```mermaid
sequenceDiagram
    autonumber
    participant UI as Frontend (Chat / Graph)
    participant Cmd as commands::execution
    participant Runtime as ExecutionRuntime
    participant Planner as ReAct Planner
    participant LLM as LlmClient (OpenAI / Claude / Ollama)
    participant Exec as Executor
    participant Reg as ToolRegistry
    participant Tool as Native Tool (e.g. get_system_stats)
    participant DB as SQLite (dex.db)

    UI->>Cmd: start_execution(goal)
    Cmd->>Runtime: start_execution(goal)
    Runtime->>Runtime: Emit ExecutionStarted
    Runtime->>Planner: create_plan(goal, tools)
    alt LLM Configured
        Planner->>LLM: generate_plan(goal, tool_schemas, context)
        LLM-->>Planner: JSON Plan Steps
    else Offline Fallback
        Planner->>Planner: Deterministic Pattern Matcher
    end
    Planner-->>Runtime: ExecutionPlan (v1)
    Runtime->>Runtime: Emit PlanCreated (v1)
    
    loop For Each Step in Plan
        Runtime->>Exec: execute_step(step, tools)
        Exec->>Runtime: Emit StepStarted
        alt Step requires_approval == true
            Exec->>Runtime: Emit StepWaitingApproval
            Runtime-->>UI: Approval Dialog Rendered
            UI->>Cmd: approve_step(exec_id, step_id)
            Cmd->>Exec: Grant Approval
        end
        Exec->>Reg: get(tool_name).execute(args)
        Reg->>Tool: execute(args)
        Tool-->>Reg: ToolOutput / Result
        Reg-->>Exec: Observation Payload
        Exec->>Runtime: Emit ToolCompleted (StepSuccess)
    end

    Runtime->>Runtime: Synthesize Final Answer & Emit ExecutionCompleted
    Runtime->>DB: save_execution(summary, final_answer)
    DB-->>Runtime: Record Committed
```

---

## 3. SQLite Database Schema & Entity Relationships

```mermaid
erDiagram
    KV_STORE {
        TEXT key PK
        TEXT value
        INTEGER updated_at
    }

    EXECUTION_HISTORY {
        TEXT id PK
        TEXT goal
        TEXT status
        INTEGER created_at_ms
        INTEGER duration_ms
        INTEGER step_count
        INTEGER has_error
        TEXT final_answer
    }

    MEMORIES {
        TEXT key PK
        TEXT value
        INTEGER created_at_ms
    }

    APP_SETTINGS ||--o{ KV_STORE : "persisted_as"
    ONBOARDING_STATUS ||--o{ KV_STORE : "persisted_as"
    PRIVACY_POLICY ||--o{ KV_STORE : "persisted_as"
    PERSONALIZATION_PROFILE ||--o{ KV_STORE : "persisted_as"
```

---

## 4. Module Directory Structure

```text
src-tauri/src/
├── main.rs                  # Application binary entrypoint
├── lib.rs                   # Tauri setup, system tray, hotkeys & command registry
├── engine/                  # Core ReAct Execution Engine
│   ├── state.rs             # Execution, ExecutionPlan, ExecutionStep domain models
│   ├── events.rs            # ExecutionEvent discriminated union
│   ├── llm.rs               # LlmClient (OpenAI, Ollama, Claude, Groq)
│   ├── planner.rs           # ReAct planner with dynamic LLM & deterministic fallback
│   ├── executor.rs          # Step runner, approval gate & tool dispatcher
│   └── runtime.rs           # Master coordinator with SQLite history loading
├── storage/                 # Durable Persistence Subsystem
│   ├── mod.rs               # Module declarations & exports
│   └── db.rs                # SQLite thread-safe database wrapper
├── tools/                   # Native Tool Implementations
│   ├── registry.rs          # Tool trait & dynamic ToolRegistry
│   ├── system.rs            # CPU, RAM, battery & typing tools
│   ├── screen.rs            # Desktop screenshot capture tool
│   ├── files.rs             # Filesystem exploration & editing tools
│   ├── web.rs               # DuckDuckGo search & URL fetch tools
│   ├── memory.rs            # Semantic memory tools
│   └── context.rs           # Active window & Git grounding tool
├── voice/                   # Audio & Smart Dictation
│   ├── mod.rs               # VoicePipeline & VoiceSessionState
│   ├── audio.rs             # WASAPI loopback stream & resampler
│   ├── vad.rs               # Energy-based voice activity detector
│   ├── asr/                 # Vosk & Whisper speech recognition
│   ├── commands.rs          # Smart dictation formatting & backtracking
│   ├── router.rs            # Zero-latency regex command router (<0.05ms)
│   └── injector.rs          # TextInjector (Clipboard paste injection)
├── activity/                # Milestone Normalization & Timeline
├── attention/               # Attention Policy & DND Management
├── agents/                  # External Agent (Cursor / Claude Code) Monitor
├── context/                 # Win32 Foreground & Git Context Collector
├── personalization/         # AppStyleMapping & Casing Profile Manager
├── models/                  # Local Model Discovery & Streaming Downloader
├── privacy/                 # PrivacyGate & DataEgressPolicy
├── onboarding/              # First-Run Wizard & Hardware Inspector
└── commands/                # 54 Tauri Invocable IPC Handlers
```
