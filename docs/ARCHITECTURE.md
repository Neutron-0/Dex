# DEX System Architecture & Unified Topology

> **Specification**: Revision 5.0 (Hands-Free Zero-Touch Computing Release)  
> **Target OS**: Windows 10 / 11 (Win32 Native APIs, GDI/DirectX, WASAPI, UI Automation COM)  
> **Framework**: Tauri v2, Rust 2021, React 19, TypeScript, Tailwind CSS v4, Zustand 5, React Flow  
> **Version**: `v0.3.0 Release`

---

## 1. Unified Subsystem Topology

Dex operates under a **Single Authoritative Execution Engine with Multiple Reactive Projections** model.

```mermaid
graph TD
    subgraph WindowsOS ["Windows Operating System (Host)"]
        WASAPI["WASAPI Audio Microphone + Loopback"]
        Win32API["Win32 Kernel & DWM APIs"]
        UIACOM["Windows UI Automation COM Server"]
        GlobalHotkeys["System-Wide Global Shortcuts (F8 / F9)"]
        SysTray["Windows System Tray"]
    end

    subgraph Subsystems ["Rust Backend Subsystems (src-tauri/src/)"]
        subgraph SubsystemVoice ["Voice & Audio Pipeline"]
            PlaybackGate["Playback-Gated Echo Suppression"]
            WakeWord["Vosk Grammar Wake-Word & Stop Detector"]
            ASR["Local ASR (Parakeet via transcribe.cpp + Vosk)"]
            VoiceRouter["Fast Regex Router (<0.05ms)"]
            SmartDictation["3-Layer Dictation Cleanup (Deterministic + ONNX + Optional Holo)"]
            TextInjector["Generation-Safe Text Injector (Focus/Password/Clipboard Guard)"]
        end

        subgraph SubsystemPerception ["Perception & Actuation Subsystem"]
            UIAEngine["Windows UIA Tree Extractor (0-15ms)"]
            SomOverlay["Set-of-Mark (SOM) Numbered Badge Model"]
            DpiNormalizer["Multi-Monitor DPI Normalizer (0..65535)"]
            VlmPerception["Dual-Path VLM Perception & Visual Grounding"]
            BrowserBridge["Chrome Native Messaging DOM Bridge"]
            ConPtyManager["ConPTY Interactive Shell Multiplexer"]
        end

        subgraph SubsystemCore ["Authoritative Execution Core"]
            ExecRuntime["ExecutionRuntime (Master Coordinator)"]
            Planner["ReAct Multi-Step Planner & Replanner"]
            Executor["Step Dispatcher & Approval Gate"]
            LlmClient["LlmClient (Local 127.0.0.1 Holo3.1-4B)"]
            ToolRegistry["ToolRegistry (36 Native Tools)"]
        end

        subgraph SubsystemStorage ["Durable SQLite Persistence"]
            DB[("Embedded SQLite (dex.db)")]
            KVTable["kv_store"]
            ExecTable["execution_history"]
            MemTable["memories"]
            ConvTable["conversations & conversation_messages"]
        end

        subgraph SubsystemAmbient ["Ambient Intelligence & Proactive Supervisor"]
            AgentMonitor["External Agent Monitor (Cursor / Claude)"]
            ActivityBus["Activity Bus (Milestone Normalizer)"]
            TimelineStore["Bounded Timeline Store (500 items)"]
            AttentionPolicy["Attention Policy (DND / Focus / Normal)"]
            Diagnostics["Attention Diagnostics"]
            ContextEngine["Context Engine (Win32 Foreground & Git)"]
            Personalization["Personalization & Casing Profile"]
            ModelManager["Model Manager & Streaming Downloader"]
            ProactiveEngine["Proactive Perception & Suggestion Queue"]
            PrivacyGate["PrivacyGate & DataEgressPolicy"]
        end
    end

    subgraph IPC ["Tauri v2 Inter-Process Communication"]
        IPCCommands["54 Invocable Commands"]
        IPCEvents["8 Real-Time Event Broadcast Streams"]
    end

    subgraph Frontend ["React 19 Frontend (src/)"]
        ErrorBoundary["React ErrorBoundary"]
        AppLayout["AppLayout Split View"]
        ChatView["ChatView (Transcript & Approvals)"]
        GraphView["ExecutionGraph (React Flow Canvas)"]
        PetCanvas["PetCanvas (Vector Wisp Companion)"]
        DictationHUD["DictationHUD (Floating Waveform & SOM Badges)"]
    end

    WASAPI --> AudioAEC --> WakeWord --> ASR --> SmartDictation --> TextInjector --> Win32API
    ASR --> VoiceRouter
    ASR --> VoiceTextEdit
    VoiceRouter -->|Direct Deterministic Match| ToolRegistry
    VoiceRouter -->|Complex / Multi-Step Goal| ExecRuntime
    GlobalHotkeys -->|hotkey:trigger| IPCEvents

    ExecRuntime <--> Planner
    ExecRuntime <--> Executor
    ExecRuntime <--> LlmClient
    Executor <--> ToolRegistry
    ToolRegistry <--> UIAEngine
    ToolRegistry <--> SomOverlay
    ToolRegistry <--> DpiNormalizer
    ToolRegistry <--> VlmPerception
    ToolRegistry <--> BrowserBridge
    ToolRegistry <--> ConPtyManager
    ToolRegistry <--> Win32API

    UIAEngine <--> UIACOM
    BrowserBridge <--> Win32API
    ConPtyManager <--> Win32API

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
    AudioAEC -->|voice:event| IPCEvents
    ProactiveEngine -->|proactive:suggestions| IPCEvents

    IPCEvents --> ChatView
    IPCEvents --> GraphView
    IPCEvents --> PetCanvas
    IPCEvents --> DictationHUD
```

---

## 2. Execution State Machine

```mermaid
stateDiagram-v2
    [*] --> Idle: App Startup

    Idle --> Listening: Wake Word Detected / PTT Hotkey (F8)
    Idle --> Planning: Voice Command / Chat Prompt Received (F9)

    Listening --> Routing: Speech Segment Completed
    Routing --> DirectActuation: Deterministic Intent Match (<0.05ms)
    Routing --> Planning: Multi-Step Goal Required

    DirectActuation --> Idle: Fast Win32 / UIA / SOM Action Done

    Planning --> StepExecution: Plan Formulated (v1)
    StepExecution --> WaitingApproval: Sensitive Tool (e.g. Write File / ConPTY)
    WaitingApproval --> StepExecution: User Approves
    WaitingApproval --> Replanning: User Rejects / Error Encountered

    StepExecution --> StepExecution: Next Plan Step
    StepExecution --> Replanning: Step Fails (Self-Correction)
    Replanning --> StepExecution: New Steps Formulated (v2)

    StepExecution --> Synthesizing: All Steps Completed
    Synthesizing --> Completed: Final Answer Formatted
    Completed --> Idle: Return to Standby
```
