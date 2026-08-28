# DEX System Architecture & Unified Topology

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Target OS**: Windows 10 / 11 (Win32 Native APIs, GDI/DirectX, WASAPI)  
> **Framework**: Tauri v2, Rust 2021, React 19, TypeScript, Tailwind CSS v4, Zustand 5, React Flow  
> **Version**: `v0.3.0 Release`

---

## 1. Unified Subsystem Topology

Dex operates under a **Single Authoritative Execution Engine with Multiple Reactive Projections** model.

```mermaid
graph TD
    subgraph WindowsOS ["Windows Operating System (Host)"]
        WASAPI["WASAPI Audio Loopback / Mic"]
        Win32API["Win32 Kernel & DWM APIs"]
        GlobalHotkeys["System-Wide Global Shortcuts (F8 / F9)"]
        SysTray["Windows System Tray"]
    end

    subgraph Subsystems ["Rust Backend Subsystems (src-tauri/src/)"]
        subgraph SubsystemVoice ["Subsystem 2 & 3: Voice & Router"]
            VAD["Local Energy VAD & Resampler"]
            ASR["Offline ASR (Vosk / Whisper)"]
            VoiceRouter["Fast Regex Router (<0.05ms)"]
            SmartDictation["Smart Dictation Formatter"]
            TextInjector["Text Injector (Clipboard Paste)"]
        end

        subgraph SubsystemCore ["Subsystem 1: Authoritative Execution Engine"]
            ExecRuntime["ExecutionRuntime (Master Coordinator)"]
            Planner["ReAct Multi-Step Planner & Replanner"]
            Executor["Step Dispatcher & Approval Gate"]
            LlmClient["LlmClient (OpenAI / Ollama / Claude)"]
            ToolRegistry["ToolRegistry (15 Native Tools)"]
        end

        subgraph SubsystemStorage ["Subsystem 10: Durable SQLite Persistence"]
            DB[("Embedded SQLite (dex.db)")]
            KVTable["kv_store"]
            ExecTable["execution_history"]
            MemTable["memories"]
        end

        subgraph SubsystemAmbient ["Subsystem 4, 5, 7, 8, 9: Ambient Intelligence"]
            AgentMonitor["External Agent Monitor (Cursor / Claude)"]
            ActivityBus["Activity Bus (Milestone Normalizer)"]
            TimelineStore["Bounded Timeline Store (500 items)"]
            AttentionPolicy["Attention Policy (DND / Focus / Normal)"]
            Diagnostics["Attention Diagnostics"]
            ContextEngine["Context Engine (Win32 Foreground & Git)"]
            Personalization["Personalization & Casing Profile"]
            ModelManager["Model Manager & Streaming Downloader"]
            ProactiveEngine["Proactive Engine & Suggestion Queue"]
            PrivacyGate["PrivacyGate & DataEgressPolicy"]
        end
    end

    subgraph IPC ["Tauri v2 Inter-Process Communication"]
        IPCCommands["54 Invocable Commands"]
        IPCEvents["6 Real-Time Event Broadcast Streams"]
    end

    subgraph Frontend ["React 19 Frontend (src/)"]
        ErrorBoundary["React ErrorBoundary"]
        AppLayout["AppLayout Split View"]
        ChatView["ChatView (Transcript & Approvals)"]
        GraphView["ExecutionGraph (React Flow Canvas)"]
        PetCanvas["PetCanvas (Vector Wisp Companion)"]
        DictationHUD["DictationHUD (Floating Waveform)"]
    end

    WASAPI --> VAD --> ASR --> SmartDictation --> TextInjector --> Win32API
    ASR --> VoiceRouter
    VoiceRouter -->|Direct Deterministic Match| ToolRegistry
    VoiceRouter -->|Complex / Fallback Goal| ExecRuntime
    GlobalHotkeys -->|hotkey:trigger| IPCEvents

    ExecRuntime <--> Planner
    ExecRuntime <--> Executor
    ExecRuntime <--> LlmClient
    Executor <--> ToolRegistry
    ToolRegistry <--> Win32API

    ExecRuntime <--> DB
    PrivacyGate <--> DB
    Personalization <--> DB
    ModelManager <--> DB
    DB --- KVTable
    DB --- ExecTable
    DB --- MemTable

    ExecRuntime --> ActivityBus
    AgentMonitor --> ActivityBus
    ActivityBus --> TimelineStore
    ActivityBus --> AttentionPolicy --> Diagnostics
    ActivityBus --> ProactiveEngine

    ExecRuntime -->|execution:event| IPCEvents
    VAD -->|voice:event| IPCEvents
    ActivityBus -->|activity:event| IPCEvents
    AttentionPolicy -->|attention:decision| IPCEvents
    ProactiveEngine -->|pet:state & proactive:suggestions| IPCEvents
    ModelManager -->|models:download_progress| IPCEvents

    IPCEvents --> Frontend
    Frontend --> IPCCommands --> Subsystems
```

---

## 2. ReAct Execution Engine State Machine

```mermaid
stateDiagram-v2
    [*] --> Idle

    Idle --> Received : Goal Received (User / Voice / Proactive)
    Received --> Understanding : Parse Context & Target Applications
    Understanding --> Planning : Decompose Goal into Steps

    state Planning {
        [*] --> CheckDeterministic
        CheckDeterministic --> LocalRoute : Pattern Matches (<0.05ms)
        CheckDeterministic --> LLMReasoning : Complex Goal
        LLMReasoning --> CreatePlanV1 : Steps Generated
        LocalRoute --> CreatePlanV1 : Steps Generated
    }

    Planning --> Executing : Plan Created (Emit PlanCreated)

    state Executing {
        [*] --> StepStart
        StepStart --> CheckApproval : Step Needs Approval?
        CheckApproval --> WaitingApproval : Yes (Sensitive Action)
        WaitingApproval --> StepStart : User Approved
        WaitingApproval --> Failed : User Rejected
        CheckApproval --> ToolCall : No Approval Needed
        ToolCall --> ToolExecution : Dispatch to ToolRegistry
        ToolExecution --> Observation : Tool Completed
        Observation --> StepFinished : Evaluate Output
    }

    Executing --> Replanning : Step Failed / Observation Requires Pivot
    Replanning --> Executing : Plan v2+ Appended

    Executing --> Completed : All Steps Finished (Success)
    Executing --> Failed : Unrecoverable Step Error
    Executing --> Cancelled : User Aborted Run

    Completed --> PersistDB : Save Summary & ACID Durability
    Failed --> PersistDB : Save Error Summary
    Cancelled --> PersistDB

    PersistDB --> Idle : Ready for Next Goal
```

---

## 3. Subsystem Directory Mapping

| Subsystem | Rust Module Path | Primary Responsibilities |
|---|---|---|
| **1. Execution Engine** | `src-tauri/src/engine/` | Master `ExecutionRuntime`, ReAct `Planner`, `Executor`, step dependency graph, dynamic approval gating. |
| **2. Voice & Dictation** | `src-tauri/src/voice/` | WASAPI loopback, local energy VAD, Vosk/Whisper ASR, smart formatting, clipboard text injection. |
| **3. Deterministic Router** | `src-tauri/src/voice/router.rs` | Sub-millisecond ($<0.05	ext{ ms}$) regex routing for system commands, screenshots, and window controls. |
| **4. Activity & Timeline** | `src-tauri/src/activity/`, `attention/` | Normalized activity bus, rapid event deduplication, 500-item bounded timeline store, attention policy engine (DND/Focus). |
| **5. Agent Monitoring** | `src-tauri/src/agents/` | Non-invasive log tailing and session resolution for Cursor and Claude Code. |
| **6. Privacy & Security** | `src-tauri/src/privacy/`, `onboarding/` | `PrivacyGate` capability checks, outbound network `DataEgressPolicy`, `SecretRedactor`, first-run wizard. |
| **7. Context & Personalization**| `src-tauri/src/context/`, `personalization/` | Win32 foreground window inspection, Git branch resolution, TTL caching, dynamic app casing profiles. |
| **8. Local Model Manager** | `src-tauri/src/models/` | Local filesystem discovery, chunked HTTP model downloads with cancellation, zip extraction, warmup validation. |
| **9. Proactive Assistance** | `src-tauri/src/proactive/` | 60s cooldown proactive suggestions, living Null Wisp mood transitions, contextual speech bubbles. |
| **10. SQLite Storage** | `src-tauri/src/storage/` | Embedded SQLite (`rusqlite`) database with ACID persistence for key-value store, execution history, and semantic memory. |
