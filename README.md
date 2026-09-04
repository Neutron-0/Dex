# Dex — The Ultimate Zero-Touch Desktop AI Assistant & Hands-Free Computing OS

> **A native Windows ambient AI agent whose character is the interface, whose execution engine is the core operating system, and whose visual execution graph exposes what the agent is doing, why it is doing it, and what happens next.**

<p align="center">
  <strong>v0.3.0</strong> · Rust 2021 + Tauri 2 + React 19 + TypeScript 5.7 · 113 Tests Passing · 14/14 Subsystems Operational
</p>

---

## Table of Contents

- [1. Philosophy & Core Paradigm](#1-philosophy--core-paradigm)
- [2. High-Level System Architecture](#2-high-level-system-architecture)
- [3. Detailed Layer-by-Layer Architecture](#3-detailed-layer-by-layer-architecture)
- [4. Execution Engine & ReAct Loop](#4-execution-engine--react-loop)
- [5. Voice & Audio Pipeline](#5-voice--audio-pipeline)
- [6. Perception & Actuation Engine](#6-perception--actuation-engine)
- [7. Native Tool System (36 Tools)](#7-native-tool-system-36-tools)
- [8. Ambient Intelligence & Living Character](#8-ambient-intelligence--living-character)
- [9. Frontend Architecture & Reactive Projections](#9-frontend-architecture--reactive-projections)
- [10. IPC Layer — 54 Commands & 8 Event Streams](#10-ipc-layer--54-commands--8-event-streams)
- [11. Storage Architecture](#11-storage-architecture)
- [12. Security & Privacy Architecture](#12-security--privacy-architecture)
- [13. Concurrency Model & Threading](#13-concurrency-model--threading)
- [14. LLM Configuration & Multi-Provider Support](#14-llm-configuration--multi-provider-support)
- [15. First-Run Onboarding Wizard](#15-first-run-onboarding-wizard)
- [16. Design System — Obsidian Glassmorphism](#16-design-system--obsidian-glassmorphism)
- [17. Keyboard Shortcuts & Hotkeys](#17-keyboard-shortcuts--hotkeys)
- [18. Technology Stack](#18-technology-stack)
- [19. Project Structure](#19-project-structure)
- [20. Quickstart & Development](#20-quickstart--development)
- [21. Testing & Verification](#21-testing--verification)
- [22. Build & Release](#22-build--release)
- [23. Roadmap — Dex v1.0](#23-roadmap--dex-v10)
- [24. Version History](#24-version-history)
- [25. Contributing](#25-contributing)
- [26. Documentation Hub](#26-documentation-hub)
- [27. Research References & Acknowledgments](#27-research-references--acknowledgments)
- [28. License](#28-license)

---

## 1. Philosophy & Core Paradigm

Dex operates under the **Single Authoritative Execution Engine with Multiple Reactive Projections** architectural paradigm. This means:

- **One source of truth**: The Rust backend is the sole authority for all execution state, tool dispatch, voice processing, and system interaction. No execution logic lives in the frontend.
- **Multiple projections**: The React frontend renders four synchronized visual projections of the same backend state — Chat Transcript, Execution Graph, Activity Timeline, and the Living Null Wisp Companion — each consuming the same event stream but presenting it differently.
- **The character IS the interface**: Dex is not a chatbot with a mascot. The Null Wisp is a living ambient companion whose mood, animations, and speech bubbles are driven by real execution state — it thinks when planning, works when executing, celebrates on success, and dims on failure.

```mermaid
graph LR
    subgraph BackendTruth ["🦀 Rust Backend — Single Source of Truth"]
        EE["Execution Engine"]
        VP["Voice Pipeline"]
        TS["Tool System"]
        AB["Activity Bus"]
    end

    subgraph Projections ["⚛️ React Frontend — Multiple Reactive Projections"]
        P1["💬 Chat Transcript<br/><i>Human-readable conversation</i>"]
        P2["🔷 Execution Graph<br/><i>Visual DAG topology</i>"]
        P3["📊 Activity Timeline<br/><i>Milestone chronology</i>"]
        P4["🔮 Null Wisp Pet<br/><i>Living mood canvas</i>"]
    end

    EE -->|"execution:event"| P1
    EE -->|"execution:event"| P2
    AB -->|"activity:event"| P3
    EE -->|"execution:event"| P4

    style BackendTruth fill:#1a1b2e,stroke:#7c3aed,stroke-width:2px,color:#c5c6c7
    style Projections fill:#11121c,stroke:#3b82f6,stroke-width:2px,color:#c5c6c7
```

---

## 2. High-Level System Architecture

The complete system topology showing every subsystem, their interconnections, and the data flow from hardware peripherals through the Rust core to the React frontend:

```mermaid
graph TB
    subgraph UserInputs ["User Inputs & Hardware Peripherals"]
        User["👤 User (Hands-Free Voice / PTT)"]
        Mic["🎙️ WASAPI Audio + AEC<br/><i>48kHz → 16kHz resample</i>"]
        Hotkeys["⌨️ Global Hotkeys<br/><i>F8 Dictate / F9 Assistant</i>"]
        Screen["🖥️ Multi-Monitor Displays<br/><i>DPI Scaling 0..65535</i>"]
        WindowsOS["🪟 Windows OS<br/><i>Win32 & UI Automation COM</i>"]
    end

    subgraph RustBackend ["Tauri v2 Native Rust Backend (src-tauri/src/)"]
        subgraph VoiceSubsystem ["Voice & Audio Pipeline"]
            AudioAEC["AEC & Barge-In<br/>Audio Processor<br/><i>16kHz mono PCM</i>"]
            VAD["Voice Activity Detector<br/><i>RMS -45dB threshold</i><br/><i>600ms silence hangover</i>"]
            WakeWord["Porcupine / Sherpa-ONNX<br/>Wake-Word Engine<br/><i>'Hey Dex' < 5ms</i>"]
            ASR["Vosk / Whisper<br/>ASR Engine<br/><i>Local offline STT</i>"]
            SmartDictation["Smart Dictation Formatter<br/><i>Casing · Punctuation · Fillers</i>"]
            VoiceRouter["Deterministic Regex<br/>Voice Router<br/><i>~50 patterns < 0.05ms</i>"]
            TextInjector["Text Injector<br/><i>Clipboard + SendInput</i>"]
        end

        subgraph PerceptionSubsystem ["Perception & Actuation Engine"]
            UIAEngine["Windows UIA Tree Extractor<br/><i>COM traversal 0-15ms</i>"]
            SomGrid["Set-of-Mark (SOM)<br/>Numbered Visual Overlay"]
            DpiNorm["Multi-Monitor<br/>DPI Normalizer"]
            VlmEngine["Dual-Path VLM<br/>Perception & Grounding<br/><i>Local SLM + Cloud VLM</i>"]
            BrowserBridge["Chrome Native Messaging<br/>DOM Bridge<br/><i>stdin/stdout JSON pipe</i>"]
            ConPty["ConPTY Interactive<br/>Terminal Multiplexer<br/><i>ANSI escape stripping</i>"]
        end

        subgraph CoreEngine ["Authoritative Execution Core"]
            ExecCoord["ExecutionCoordinator<br/><i>Input classifier</i>"]
            ExecRuntime["ExecutionRuntime<br/><i>Master coordinator</i>"]
            LlmEngine["LlmClient<br/><i>OpenAI / Ollama /<br/>Claude / Groq</i>"]
            Planner["ReAct Multi-Step<br/>Planner & Replanner"]
            Executor["Step Dispatcher &<br/>Approval Gate"]
            ToolReg["ToolRegistry<br/><i>36 Native Tools</i>"]
        end

        subgraph AmbientSubsystem ["Ambient & Context Intelligence"]
            AgentMon["External Agent Monitor<br/><i>Cursor / Claude Code</i>"]
            ActBus["Activity Bus<br/><i>3000ms dedup · 500 items</i>"]
            AttPolicy["Attention Policy<br/><i>Normal / Focus / DND / Silent</i>"]
            Proactive["Proactive Engine<br/><i>60s cooldown per rule</i>"]
            CtxEngine["Context Engine<br/><i>Win32 FG + Git · 5s TTL</i>"]
            PrivGate["PrivacyGate &<br/>DataEgressPolicy<br/><i>SecretRedactor</i>"]
        end

        subgraph StorageSubsystem ["Durable SQLite Storage Layer"]
            SQLite[("SQLite WAL Mode<br/>(dex.db)")]
            KVStore["kv_store<br/><i>Settings & Config</i>"]
            ExecHist["execution_history<br/><i>ACID Run Records</i>"]
            MemStore["memories<br/><i>Semantic Facts</i>"]
        end
    end

    subgraph IPC ["Tauri v2 Typed IPC Layer"]
        IPCBridge["54 Invocable Commands<br/>+<br/>8 Real-Time Event Streams"]
    end

    subgraph Frontend ["React 19 Frontend Projections (src/)"]
        AppRoot["App.tsx<br/><i>Event Demuxer & Initializer</i>"]
        ExecStore["useExecutionStore<br/><i>Authoritative execution cache</i>"]
        ChatStore["useChatStore<br/><i>Transcript & Step Cards</i>"]
        GraphStore["useGraphStore<br/><i>React Flow DAG Topology</i>"]
        PetStore["usePetStore<br/><i>Null Wisp Canvas Vector</i>"]
        VoiceStore["useVoiceStore<br/><i>Live Dictation & SOM HUD</i>"]
        TimelineStore["useTimelineStore<br/><i>Milestone Chronology</i>"]
        AttentionStore["useAttentionStore<br/><i>Diagnostics & Mode</i>"]
    end

    User -->|"Hands-Free Voice / Wake Word"| Mic
    User -->|"Global Hotkeys F8/F9"| Hotkeys
    User -->|"Text Prompt"| ChatStore

    Mic --> AudioAEC --> VAD --> WakeWord --> ASR
    ASR --> SmartDictation --> TextInjector --> WindowsOS
    ASR --> VoiceRouter
    Hotkeys --> VoiceRouter

    VoiceRouter -->|"Direct 0-ms regex match"| ToolReg
    VoiceRouter -->|"Complex / Multi-Step task"| ExecCoord

    ExecCoord --> ExecRuntime
    ExecRuntime <--> LlmEngine
    ExecRuntime <--> Planner
    ExecRuntime <--> Executor
    Executor <--> ToolReg

    ToolReg <--> UIAEngine
    ToolReg <--> SomGrid
    SomGrid <--> DpiNorm
    ToolReg <--> VlmEngine
    ToolReg <--> BrowserBridge
    ToolReg <--> ConPty
    ToolReg <--> WindowsOS

    LlmEngine --> PrivGate
    ExecRuntime <--> SQLite
    SQLite --- KVStore
    SQLite --- ExecHist
    SQLite --- MemStore

    AgentMon --> ActBus
    ExecRuntime --> ActBus
    ActBus --> AttPolicy --> AttentionStore
    ActBus --> Proactive --> PetStore
    ActBus --> TimelineStore
    CtxEngine --> ExecRuntime

    ExecRuntime -->|"execution:event"| IPCBridge
    AudioAEC -->|"voice:event"| IPCBridge
    Proactive -->|"proactive:suggestions<br/>pet:state"| IPCBridge
    ActBus -->|"activity:event"| IPCBridge
    AttPolicy -->|"attention:decision"| IPCBridge

    IPCBridge --> AppRoot
    AppRoot --> ExecStore
    AppRoot --> ChatStore
    AppRoot --> GraphStore
    AppRoot --> PetStore
    IPCBridge --> VoiceStore
    IPCBridge --> TimelineStore
```

---

## 3. Detailed Layer-by-Layer Architecture

The system is organized into five distinct architectural layers, each with clear responsibilities and boundaries:

```mermaid
graph TB
    subgraph L1 ["Layer 1 — Windows Host Platform"]
        direction LR
        W1["Win32 APIs<br/>GDI/DWM"]
        W2["WASAPI<br/>Audio I/O"]
        W3["UI Automation<br/>COM Server"]
        W4["Global Shortcuts<br/>F8 / F9"]
        W5["System Tray<br/>& Notifications"]
    end

    subgraph L2 ["Layer 2 — Rust Native Backend (14 Modules)"]
        direction LR
        M1["voice/"]
        M2["audio/"]
        M3["perception/"]
        M4["execution/"]
        M5["tools/"]
        M6["llm/"]
        M7["browser/"]
        M8["terminal/"]
        M9["activity/"]
        M10["ambient/"]
        M11["context/"]
        M12["privacy/"]
        M13["storage/"]
        M14["ipc/"]
    end

    subgraph L3 ["Layer 3 — Tauri v2 IPC Bridge"]
        direction LR
        IPC1["54 #[command]<br/>Functions"]
        IPC2["8 Event<br/>Streams"]
        IPC3["Serde JSON<br/>Serialization"]
    end

    subgraph L4 ["Layer 4 — React 19 Frontend (14 Stores · 52 Files)"]
        direction LR
        S1["14 Zustand<br/>Stores"]
        S2["Feature<br/>Views"]
        S3["Layout &<br/>Navigation"]
        S4["Services &<br/>IPC Wrappers"]
    end

    subgraph L5 ["Layer 5 — Visual Projections (User-Facing)"]
        direction LR
        V1["💬 Chat<br/>Interface"]
        V2["🔷 Execution<br/>Graph"]
        V3["📊 Activity<br/>Timeline"]
        V4["🔮 Null Wisp<br/>Companion"]
        V5["🎤 Voice<br/>HUD"]
        V6["🔢 SOM<br/>Overlay"]
    end

    L1 --> L2
    L2 --> L3
    L3 --> L4
    L4 --> L5

    style L1 fill:#1e293b,stroke:#64748b,stroke-width:2px,color:#e2e8f0
    style L2 fill:#1a1b2e,stroke:#7c3aed,stroke-width:2px,color:#c5c6c7
    style L3 fill:#172554,stroke:#3b82f6,stroke-width:2px,color:#bfdbfe
    style L4 fill:#14532d,stroke:#22c55e,stroke-width:2px,color:#bbf7d0
    style L5 fill:#431407,stroke:#f97316,stroke-width:2px,color:#fed7aa
```

### Rust Backend Module Map

| Module | Directory | Responsibility |
|:---|:---|:---|
| **voice** | `src-tauri/src/voice/` | Wake word detection, ASR transcription, smart dictation formatting, deterministic voice routing |
| **audio** | `src-tauri/src/audio/` | WASAPI audio capture at 48kHz, 16kHz resampling, AEC, barge-in detection, TTS playback |
| **perception** | `src-tauri/src/perception/` | Windows UIA tree extraction, Set-of-Mark overlay, DPI normalization, dual-path VLM grounding |
| **execution** | `src-tauri/src/execution/` | ReAct execution runtime, plan generation, step dispatch, replanning on failure, approval gate |
| **tools** | `src-tauri/src/tools/` | ToolRegistry with 36 native tools, ToolHandler trait, OpenAI-compatible JSON schema generation |
| **llm** | `src-tauri/src/llm/` | Multi-provider LLM client (OpenAI, Ollama, Claude, Groq), system prompt, streaming |
| **browser** | `src-tauri/src/browser/` | Chrome Native Messaging bridge, DOM tree inspector, tab management, JS evaluation |
| **terminal** | `src-tauri/src/terminal/` | ConPTY pseudo-console multiplexer, ANSI escape stripping, multi-session management |
| **activity** | `src-tauri/src/activity/` | Activity bus with 3000ms dedup, external agent monitor (Cursor, Claude Code), log tailing |
| **ambient** | `src-tauri/src/ambient/` | Attention policy state machine, proactive suggestion engine, pet mood FSM |
| **context** | `src-tauri/src/context/` | Win32 foreground window detection, Git branch/status, 5000ms TTL cache |
| **privacy** | `src-tauri/src/privacy/` | PrivacyGate capability matrix, SecretRedactor regex patterns, DataEgressPolicy enforcement |
| **storage** | `src-tauri/src/storage/` | SQLite WAL database, key-value store, execution history, semantic memory |
| **ipc** | `src-tauri/src/ipc/` | 54 Tauri `#[command]` functions, 8 real-time event emitters |

---

## 4. Execution Engine & ReAct Loop

The execution engine is the brain of Dex. It implements the **ReAct (Reason + Act)** agent architecture, where the LLM alternates between reasoning about what to do and taking concrete actions through tools.

### Execution State Machine

```mermaid
stateDiagram-v2
    [*] --> Idle

    Idle --> Received: User input received
    Received --> Understanding: Classify input type
    Understanding --> FastRouting: Direct voice command
    Understanding --> Planning: Complex multi-step task

    FastRouting --> Executing: Regex match → Tool dispatch
    Planning --> Executing: LLM generates plan

    Executing --> Observing: Tool returns result
    Executing --> WaitingApproval: Sensitive tool flagged

    WaitingApproval --> Executing: User approves
    WaitingApproval --> Failed: User rejects

    Observing --> Deciding: Evaluate observation
    Deciding --> Executing: Next step ready
    Deciding --> Replanning: Step failed / unexpected
    Deciding --> Completed: All steps done

    Replanning --> Planning: LLM generates revised plan

    Completed --> Idle: Reset
    Failed --> Idle: Reset

    Executing --> Paused: User pauses
    Paused --> Executing: User resumes
    Executing --> Cancelled: User cancels
    Cancelled --> Idle: Reset

    state Executing {
        [*] --> DispatchTool
        DispatchTool --> AwaitResult
        AwaitResult --> ProcessOutput
        ProcessOutput --> [*]
    }
```

### End-to-End Execution Flow

```mermaid
sequenceDiagram
    autonumber
    actor User as User (Hands-Free)
    participant Mic as Microphone<br/>& AEC Filter
    participant Wake as Wake Word Engine<br/>("Hey Dex")
    participant ASR as Vosk/Whisper<br/>ASR Engine
    participant Router as Voice Router<br/>(~50 regex)
    participant Coord as ExecutionCoordinator
    participant Runtime as ExecutionRuntime<br/>(ReAct Loop)
    participant LLM as LlmClient<br/>(Multi-Provider)
    participant Tools as ToolRegistry<br/>(36 Native Tools)
    participant Privacy as PrivacyGate
    participant IPC as Tauri Event Stream
    participant UI as React 19 Frontend<br/>(4 Projections)

    alt Hands-Free Voice Command ("Hey Dex, show numbers on screen")
        User->>Mic: "Hey Dex, show numbers"
        Mic->>Mic: AEC + 48kHz→16kHz resample
        Mic->>Wake: 16kHz PCM frames
        Wake->>Wake: Detect wake word (< 5ms)
        Wake->>ASR: Activate command stream
        ASR->>ASR: Local offline transcription
        ASR->>Router: "show numbers"
        Router->>Router: Regex match < 0.05ms
        Router->>Tools: show_som_numbers()
        Tools->>Tools: Extract UIA tree (0-15ms)
        Tools->>Tools: Generate numbered badges
        Tools->>IPC: Emit SOM badges
        IPC->>UI: Render badge overlay (1..N)
        User->>Mic: "Click 14"
        ASR->>Router: "click 14"
        Router->>Tools: click_som_number(14)
        Tools->>Tools: DPI-normalized Win32 click
        Tools->>IPC: Dismiss badges
        IPC->>UI: Clear overlay
    else Complex Multi-Step Task ("Open terminal and run cargo test")
        User->>Mic: "Hey Dex, run all the tests"
        Mic->>Wake: Detect wake word
        Wake->>ASR: Transcribe
        ASR->>Router: "run all the tests"
        Router->>Coord: No regex match → ComplexTask
        Coord->>Runtime: handle_complex_task()
        Runtime->>Privacy: Check egress policy
        Privacy-->>Runtime: Approved
        Runtime->>LLM: Generate execution plan
        LLM-->>Runtime: Plan with 3 steps
        Runtime->>IPC: Emit PlanCreated event
        IPC->>UI: Render Graph nodes + Chat step cards + Pet → "thinking"
        
        loop For each step in plan
            Runtime->>Tools: Step N: dispatch tool
            Tools-->>Runtime: ToolOutput (success/failure)
            Runtime->>IPC: Emit StepCompleted event
            IPC->>UI: Update node status + step card + Pet → "working"
        end

        Runtime->>Runtime: Synthesize final answer
        Runtime->>IPC: Emit ExecutionCompleted
        IPC->>UI: Graph nodes → green · Pet → "happy" · Chat → final answer
    end
```

### Key Data Structures

The execution engine operates on these core types:

| Type | Fields | Description |
|:---|:---|:---|
| **`ExecutionPlan`** | `version`, `goal`, `steps[]`, `created_at_ms`, `replan_reason` | An ordered plan of steps the agent will execute |
| **`ExecutionStep`** | `id`, `step_number`, `intent`, `thought`, `tool_name`, `tool_arguments`, `dependencies[]`, `status`, `requires_approval` | A single action in the plan with its reasoning |
| **`StepResult`** | `success`, `output`, `error`, `duration_ms` | The outcome of executing a step |
| **`ExecutionEvent`** | 18 discriminated union variants | Real-time event stream for frontend projection |
| **`DependencyType`** | `control_flow` or `data_flow { output_key, input_arg }` | How steps relate to each other |

### Replanning on Failure

When a step fails, the engine doesn't just stop — it **replans**. The failed step's error is fed back to the LLM along with the original goal and all previous observations, and a revised plan is generated:

```mermaid
flowchart LR
    A["Step Fails"] --> B["Collect Error +<br/>Previous Observations"]
    B --> C["Send to LLM with<br/>original goal"]
    C --> D["LLM generates<br/>revised plan"]
    D --> E["Emit PlanUpdated<br/>event"]
    E --> F["Resume execution<br/>with new steps"]
    F --> G{"Next step<br/>succeeds?"}
    G -->|Yes| H["Continue plan"]
    G -->|No| I["Fail execution<br/>(max retries)"]

    style A fill:#be123c,stroke:#f43f5e,color:#fff
    style D fill:#7c3aed,stroke:#8b5cf6,color:#fff
    style H fill:#059669,stroke:#10b981,color:#fff
```

---

## 5. Voice & Audio Pipeline

Dex's voice system is a fully local, privacy-first audio pipeline that enables hands-free desktop computing. No audio ever leaves the device unless explicitly configured.

### Voice Pipeline Architecture

```mermaid
flowchart TB
    subgraph AudioHardware ["Hardware Audio Layer"]
        Mic["🎙️ Default Input Device"]
        Speaker["🔊 Default Output Device"]
    end

    subgraph AudioCapture ["WASAPI Audio Capture"]
        WASAPI["WASAPI Capture<br/><i>48kHz stereo</i>"]
        Resample["Resampler<br/><i>48kHz → 16kHz mono</i>"]
        RingBuf["Ring Buffer<br/><i>50ms chunks</i>"]
        AEC["Acoustic Echo<br/>Cancellation<br/><i>Subtract playback signal</i>"]
        BargeIn["Barge-In Detector<br/><i>User speaks during TTS</i>"]
    end

    subgraph VADBlock ["Voice Activity Detection"]
        RMS["RMS Energy<br/>Calculator"]
        Threshold["-45 dB<br/>Threshold Gate"]
        Hangover["600ms Silence<br/>Hangover Buffer"]
    end

    subgraph WakeWordBlock ["Wake Word Detection"]
        Porcupine["Porcupine Engine<br/><i>Primary · < 5ms</i>"]
        SherpaONNX["Sherpa-ONNX<br/><i>Fallback engine</i>"]
        WakeModel["hey-dex_en_windows.ppn<br/><i>Custom wake word model</i>"]
    end

    subgraph ASRBlock ["Automatic Speech Recognition"]
        VoskEngine["Vosk ASR<br/><i>vosk-model-small-en-us</i><br/><i>50MB · 0.15s latency</i>"]
        WhisperEngine["Whisper GGML<br/><i>Optional · feature-gated</i>"]
        PartialResult["Partial Transcript<br/><i>Progressive display</i>"]
        FinalResult["Final Transcript<br/><i>Confidence scored</i>"]
    end

    subgraph FormattingBlock ["Smart Dictation Formatter"]
        FillerRemoval["Filler Removal<br/><i>'um', 'uh', 'like'</i>"]
        SpokenPunct["Spoken Punctuation<br/><i>'period' → '.'</i><br/><i>'comma' → ','</i><br/><i>'new line' → '\\n'</i>"]
        Backtrack["Backtracking<br/><i>'scratch that'</i><br/><i>'correction [X]'</i>"]
        DevCasing["Context-Aware Casing<br/><i>TS/JS → camelCase</i><br/><i>Rust/Python → snake_case</i><br/><i>Prose → Sentence case</i>"]
        SentenceCap["Auto-Capitalization<br/><i>After sentence boundaries</i>"]
    end

    subgraph RoutingBlock ["Voice Command Router"]
        RegexEngine["Regex Pattern<br/>Matcher<br/><i>~50 patterns</i>"]
        DirectCmd["DirectCommand<br/><i>tool_name + params</i>"]
        ComplexTask["ComplexTask<br/><i>→ ExecutionRuntime</i>"]
        DictationOut["Dictation<br/><i>→ Text Injector</i>"]
    end

    subgraph InjectionBlock ["Text Injection"]
        Clipboard["arboard Clipboard<br/><i>Ctrl+V paste</i>"]
        SendInput["Win32 SendInput<br/><i>Keystroke fallback</i>"]
    end

    Mic --> WASAPI --> Resample --> RingBuf --> AEC
    Speaker -.->|Playback signal| AEC
    AEC --> BargeIn
    AEC --> RMS --> Threshold --> Hangover

    Hangover -->|Voice detected| Porcupine
    Porcupine -.->|Fallback| SherpaONNX
    WakeModel --> Porcupine

    Porcupine -->|Wake detected| VoskEngine
    VoskEngine -.->|Alt backend| WhisperEngine
    VoskEngine --> PartialResult
    VoskEngine --> FinalResult

    FinalResult --> FillerRemoval --> SpokenPunct --> Backtrack --> DevCasing --> SentenceCap

    SentenceCap --> RegexEngine

    RegexEngine -->|"'click 14', 'show numbers'"| DirectCmd
    RegexEngine -->|"'run tests', 'fix the bug'"| ComplexTask
    RegexEngine -->|"Prose / unmatched"| DictationOut

    DictationOut --> Clipboard
    Clipboard -.->|Fallback| SendInput

    style AudioHardware fill:#1e293b,stroke:#475569,color:#e2e8f0
    style ASRBlock fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style RoutingBlock fill:#172554,stroke:#06b6d4,color:#bfdbfe
```

### Voice Modes

| Mode | Trigger | Behavior |
|:---|:---|:---|
| **Idle** | Default state | Wake word detection only ("Hey Dex") |
| **Dictation** | F8 / Alt+V | ASR → Smart Formatting → Text injection into active window |
| **Command** | F9 / Ctrl+Shift+A | ASR → Voice Router → Tool dispatch or LLM planning |
| **Always-On** | Continuous listening | Permanent hands-free mode (configurable) |

### Voice Router Pattern Examples

| Pattern | Route | Latency |
|:---|:---|:---|
| `click (number )?\d+` | `click_som_number(n)` | < 0.05ms |
| `show numbers` | `show_som_numbers()` | < 0.05ms |
| `open (.+)` | `focus_window(name)` | < 0.05ms |
| `take (a )?screenshot` | `take_screenshot()` | < 0.05ms |
| `volume (up\|down\|mute)` | `control_hardware_setting()` | < 0.05ms |
| `search (for )?(.+)` | `web_search(query)` | < 0.05ms |
| `type (.+)` | `type_text(text)` | < 0.05ms |
| Unmatched | → ExecutionRuntime | LLM latency |

---

## 6. Perception & Actuation Engine

Dex "sees" the desktop through three complementary perception systems:

### Perception Architecture

```mermaid
graph TB
    subgraph InputSources ["Desktop Visual Input"]
        Screen["🖥️ Active Screen(s)"]
        UITree["🌳 UI Automation Tree"]
        ChromeTab["🌐 Chrome Active Tab"]
    end

    subgraph UIA ["Windows UI Automation (COM)"]
        UiaExtract["UIA Tree Extractor<br/><i>COM IUIAutomation5</i>"]
        UiaNode["UiaNode Tree<br/><i>name · control_type ·<br/>automation_id · bounds ·<br/>children · patterns</i>"]
        UiaFind["Element Finder<br/><i>By name/type/automationId</i>"]
        UiaAct["Pattern Actuator<br/><i>InvokePattern ·<br/>TogglePattern ·<br/>ValuePattern ·<br/>SelectionPattern</i>"]
    end

    subgraph SOM ["Set-of-Mark Overlay"]
        SomGen["Badge Generator<br/><i>Extract interactive<br/>UIA elements</i>"]
        SomBadge["Numbered Badges<br/><i>SomBadge { number,<br/>label, type, bounds,<br/>center }</i>"]
        SomClick["Badge Clicker<br/><i>Resolve → DPI normalize<br/>→ Win32 mouse click</i>"]
        DPINorm["DPI Normalizer<br/><i>Per-monitor scaling<br/>0..65535 coordinate space</i>"]
    end

    subgraph VLM ["Dual-Path VLM"]
        Screenshot["Screenshot Capture<br/><i>Multi-monitor aware</i>"]
        LocalSLM["Local SLM Path<br/><i>Fast · low accuracy</i>"]
        CloudVLM["Cloud VLM Path<br/><i>Slow · high accuracy</i>"]
        Grounding["Visual Grounding<br/><i>GroundingResult {<br/>label, confidence,<br/>bbox, center }</i>"]
        Describe["Screen Description<br/><i>Natural language</i>"]
    end

    subgraph Browser ["Chrome DOM Bridge"]
        NativeMsg["Chrome Native<br/>Messaging Host<br/><i>Length-prefixed JSON</i>"]
        DOMInspect["DOM Inspector<br/><i>Simplified tree with<br/>tag, text, attrs, xpath</i>"]
        DOMActuate["DOM Actuator<br/><i>Click · Type · Scroll ·<br/>JS evaluate</i>"]
        TabMgr["Tab Manager<br/><i>List / Switch tabs</i>"]
    end

    Screen --> UiaExtract --> UiaNode
    UiaNode --> UiaFind --> UiaAct

    UiaNode --> SomGen --> SomBadge --> SomClick
    SomClick --> DPINorm

    Screen --> Screenshot
    Screenshot --> LocalSLM --> Grounding
    Screenshot --> CloudVLM --> Grounding
    Screenshot --> CloudVLM --> Describe

    ChromeTab --> NativeMsg
    NativeMsg --> DOMInspect
    NativeMsg --> DOMActuate
    NativeMsg --> TabMgr

    style SOM fill:#431407,stroke:#f59e0b,color:#fed7aa
    style VLM fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style UIA fill:#172554,stroke:#3b82f6,color:#bfdbfe
```

### Set-of-Mark (SOM) — Hands-Free Visual Targeting

SOM is the core innovation enabling hands-free GUI interaction. When the user says "show numbers", Dex:

1. **Extracts** all interactive UI elements from the Windows UI Automation tree (buttons, links, inputs, checkboxes)
2. **Assigns** each element a numbered badge (1, 2, 3, ... N)
3. **Renders** an amber/black overlay with badges positioned at each element's center coordinates
4. **Waits** for the user to say "click 14" — the number maps to a specific element
5. **Performs** a DPI-normalized Win32 mouse click at the element's screen coordinates

This approach is grounded in the [Set-of-Mark Visual Prompting](https://arxiv.org/abs/2310.11441) research paper.

---

## 7. Native Tool System (36 Tools)

All tools implement the async `Tool` trait and are registered in the `ToolRegistry`. Each tool has an OpenAI-compatible JSON Schema for LLM function calling.

### Tool Architecture

```mermaid
graph LR
    subgraph ToolSystem ["Tool System Architecture"]
        LLM["LLM Response<br/><i>Function call with<br/>tool_name + arguments</i>"]
        Registry["ToolRegistry<br/><i>HashMap&lt;String, ToolDef&gt;</i>"]
        Schema["get_schema()<br/><i>OpenAI-compatible<br/>JSON Schema array</i>"]
        Dispatch["execute(name, params)<br/><i>Dynamic dispatch</i>"]
    end

    subgraph SafetyGate ["Safety Classification"]
        Safe["✅ Safe<br/><i>Read-only operations</i>"]
        Approval["⚠️ NeedsApproval<br/><i>Write/execute ops</i>"]
        Blocked["🚫 Blocked<br/><i>Destructive operations</i>"]
    end

    subgraph Categories ["Tool Categories"]
        Cat1["🖥️ System & Windows (8)"]
        Cat2["📟 Interactive Terminal (4)"]
        Cat3["🔢 Screen & SOM (3)"]
        Cat4["♿ UI Automation (3)"]
        Cat5["👁️ VLM Perception (2)"]
        Cat6["🌐 Browser Automation (3)"]
        Cat7["📁 Files & Code (7)"]
        Cat8["🎤 Voice Text (1)"]
        Cat9["🌍 Web & Memory (5)"]
    end

    LLM --> Registry
    Registry --> Schema
    Registry --> Dispatch
    Dispatch --> SafetyGate
    SafetyGate --> Categories

    style SafetyGate fill:#431407,stroke:#f59e0b,color:#fed7aa
```

### Complete Tool Catalog

#### 🖥️ System & Windows (8 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `system_stats` | ✅ | CPU, RAM, disk usage, and uptime via `sysinfo` crate |
| `list_windows` | ✅ | Enumerate all visible windows via Win32 `EnumWindows` |
| `focus_window` | ✅ | Bring a window to foreground via `SetForegroundWindow` |
| `type_text` | 🔒 | Simulate keyboard input via `SendInput` API |
| `active_context` | ✅ | Returns foreground window title + process + git branch |
| `execute_terminal` | 🔒 | One-shot PowerShell command via `Command::new()` |
| `snap_window` | ✅ | Snap window left/right/maximize/minimize via `SetWindowPos` |
| `control_hardware_setting` | ✅ | Volume/Mute via `IAudioEndpointVolume`, Brightness via `SetMonitorBrightness` |

#### 📟 Interactive Terminal (4 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `terminal_create_session` | 🔒 | Create a persistent ConPTY pseudo-console session |
| `terminal_send_input` | ✅ | Write commands/text to a session's stdin pipe |
| `terminal_read_output` | ✅ | Read stdout with ANSI escape code stripping (`\x1b\[[0-9;]*[a-zA-Z]`) |
| `terminal_close_session` | ✅ | Terminate and clean up a terminal session |

#### 🔢 Screen & Set-of-Mark (3 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `take_screenshot` | ✅ | Multi-monitor screenshot capture via `screenshots` crate |
| `show_som_numbers` | ✅ | Generate numbered badge overlay from UIA interactive elements |
| `click_som_number` | ✅ | Click a badge number with DPI-normalized coordinates |

#### ♿ Windows UI Automation (3 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `find_ui_element` | ✅ | Find elements by name/type/automationId in the UIA COM tree |
| `ui_automation_actuator` | ✅ | Invoke UIA patterns (Invoke, Toggle, Value, Selection) directly |
| `dump_window_accessibility_tree` | ✅ | Full UIA tree dump for a window (0-15ms traversal) |

#### 👁️ VLM Perception (2 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `vlm_visual_ground` | ✅ | Send screenshot + query to VLM, get bounding boxes with coordinates |
| `vlm_describe_screen` | ✅ | Send screenshot to VLM, get natural language description |

#### 🌐 Browser Automation (3 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `browser_dom_inspect` | ✅ | Extract simplified DOM tree from active Chrome tab |
| `browser_actuate` | ✅ | Click, type, scroll, evaluate JS in Chrome via Native Messaging |
| `browser_tabs` | ✅ | List and switch Chrome tabs |

#### 📁 Files & Code (7 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `read_file` | ✅ | Read file content with line numbers |
| `write_file` | 🔒 | Write/create files with automatic directory creation |
| `list_directory` | ✅ | List directory contents with metadata (size, type) |
| `search_files` | ✅ | Regex search across files (ripgrep-style) |
| `code_edit` | 🔒 | Precision line-range text replacement with duplicate-match guards |
| `apply_patch` | 🔒 | Apply unified diff patches to files |
| `git_status` | ✅ | Returns `git status --porcelain` + branch + remote |

#### 🎤 Voice Text Manipulation (1 Tool)

| Tool | Approval | Description |
|:---|:---:|:---|
| `voice_text_edit` | ✅ | Spoken text manipulation: select, replace, delete, indent, case transform |

#### 🌍 Web & Memory (5 Tools)

| Tool | Approval | Description |
|:---|:---:|:---|
| `web_search` | ✅ | DuckDuckGo search via HTML scraping |
| `fetch_url` | ✅ | HTTP GET with HTML-to-text content extraction |
| `remember` | ✅ | Store a semantic fact in SQLite `memories` table |
| `recall` | ✅ | Search memories by keyword/semantic similarity |
| `list_memories` | ✅ | List all stored long-term memories |

> 🔒 = Requires explicit user approval before execution (approval gate pauses the ReAct loop)

---

## 8. Ambient Intelligence & Living Character

### Activity Bus & External Agent Monitoring

```mermaid
flowchart TB
    subgraph Sources ["Activity Sources"]
        DexExec["Dex Execution<br/>Engine"]
        CursorIDE["Cursor IDE<br/><i>Window title patterns</i>"]
        ClaudeCode["Claude Code CLI<br/><i>~/.claude/ log tailing</i>"]
        SystemEvents["System Events<br/><i>OS notifications</i>"]
    end

    subgraph Pipeline ["Activity Processing Pipeline"]
        Normalize["Milestone<br/>Normalizer<br/><i>Standardize structs</i>"]
        Dedup["Deduplicator<br/><i>3000ms window</i>"]
        Buffer["Bounded Buffer<br/><i>500 items circular</i>"]
    end

    subgraph Consumers ["Activity Consumers"]
        AttPol["Attention Policy<br/><i>Normal / Focus /<br/>DND / Silent</i>"]
        ProEng["Proactive Engine<br/><i>60s cooldown</i>"]
        Timeline["Activity Timeline<br/><i>React UI</i>"]
    end

    subgraph Outputs ["Outputs"]
        Notify["Notification<br/><i>Toast / Sound</i>"]
        Suppress["Suppressed<br/><i>Logged only</i>"]
        Suggest["Proactive<br/>Suggestion"]
        MoodChange["Pet Mood<br/>Transition"]
    end

    DexExec --> Normalize
    CursorIDE --> Normalize
    ClaudeCode --> Normalize
    SystemEvents --> Normalize

    Normalize --> Dedup --> Buffer

    Buffer --> AttPol
    Buffer --> ProEng
    Buffer --> Timeline

    AttPol -->|"Normal mode"| Notify
    AttPol -->|"Focus/DND"| Suppress
    ProEng --> Suggest
    ProEng --> MoodChange

    style Sources fill:#1e293b,stroke:#475569,color:#e2e8f0
    style Pipeline fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style Consumers fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
```

### Attention Policy State Machine

| Mode | Notifications | Sounds | Visual Updates | Approval Gates |
|:---|:---:|:---:|:---:|:---:|
| **Normal** | ✅ All | ✅ All | ✅ All | ✅ |
| **Focused** | ⚠️ Errors/Warnings only | ⚠️ Critical only | ✅ All | ✅ |
| **Silent** | ✅ Visual only | ❌ None | ✅ All | ✅ |
| **Do Not Disturb** | ❌ None | ❌ None | ✅ Timeline only | ✅ Security only |

### Null Wisp — Living Desktop Companion

The Null Wisp is not a static mascot — it's a living, mood-driven companion rendered as a 60fps HTML5 Canvas vector animation:

```mermaid
stateDiagram-v2
    [*] --> Idle

    Idle --> Thinking: Plan created / Approval requested
    Idle --> Happy: User interaction (click)

    Thinking --> Working: Step execution begins
    Working --> Happy: Execution completed
    Working --> Error: Step failed
    Working --> Thinking: Replanning

    Happy --> Idle: 3.5s timeout
    Error --> Idle: 4s timeout

    Thinking --> Idle: Execution cancelled
    Working --> Idle: Execution cancelled/paused

    Idle --> Sleeping: Extended idle period

    note right of Idle
        Dim ambient glow
        Slow drift animation
        Violet color palette
    end note

    note right of Thinking
        Pulsing animation
        Spinning particles
        Purple color palette
    end note

    note right of Working
        Fast bobbing (4x freq)
        Active glow
        Purple-blue palette
    end note

    note right of Happy
        Bright warm glow
        Bouncing animation
        Curved happy eyes
        Pink-gold palette
    end note

    note right of Error
        Dim red glow
        Slow drift
        Rose-red palette
    end note

    note right of Sleeping
        Very dim glow
        Slow breathing
        Closed arc eyes
    end note
```

#### Rendering Pipeline

The Null Wisp is rendered in layers on an HTML5 Canvas with 60fps `requestAnimationFrame`:

1. **Outer Glow Halo** — Radial gradient with mood-specific color stops
2. **Teardrop Body Silhouette** — Dynamic cubic bézier curves with vertical gradient
3. **Shadow Core** — Deep violet ellipse defining face depth
4. **Expressive Eyes** — Procedural blink oscillator, mood-dependent shapes (ellipses for normal, arches for happy, arcs for sleeping)

Physics: Bobbing harmonic oscillator `sin(t × freq) × amplitude` with frequency acceleration during "working" mood.

---

## 9. Frontend Architecture & Reactive Projections

### Component & Store Architecture

```mermaid
graph TB
    subgraph EntryPoint ["Application Entry"]
        Main["main.tsx<br/><i>createRoot → App</i>"]
        App["App.tsx<br/><i>Event Demuxer<br/>Hotkey Router<br/>Parallel Initializer</i>"]
    end

    subgraph Layout ["Layout & Navigation"]
        AppLayout["AppLayout.tsx<br/><i>Grid: Sidebar + Main + Panels</i>"]
        Sidebar["Sidebar.tsx<br/><i>9 tabs · Pet card · v0.3.0</i>"]
        ErrorBound["ErrorBoundary.tsx<br/><i>Graceful error recovery</i>"]
    end

    subgraph Views ["Feature Views (9 Tabs)"]
        ChatView["💬 ChatView.tsx<br/><i>Messages · Step Cards ·<br/>Approval Modal · Quick Prompts</i>"]
        GraphView["🔷 ExecutionGraph.tsx<br/><i>React Flow canvas ·<br/>Dagre layout · Inspector</i>"]
        TimelineView["📊 ActivityTimeline.tsx<br/><i>Chronological milestones</i>"]
        AgentView["🤖 AgentMonitorView.tsx<br/><i>Cursor / Claude Code</i>"]
        ContextView["🎯 ContextInspectorView.tsx<br/><i>Win32 FG · Git · Casing</i>"]
        ModelView["📦 ModelManagementView.tsx<br/><i>ASR model lifecycle</i>"]
        MemoryView["🧠 MemoryView.tsx<br/><i>Semantic fact store</i>"]
        DiagView["🔍 AttentionDiagnostics.tsx<br/><i>Mode selector · Audit trail</i>"]
        SettingsView["⚙️ SettingsView.tsx<br/><i>Privacy · Dictation · LLM</i>"]
    end

    subgraph Overlays ["Persistent Overlays"]
        DictHUD["🎤 DictationHUD.tsx<br/><i>Floating bottom pill<br/>Waveform · Transcript</i>"]
        SomOvl["🔢 SomOverlay.tsx<br/><i>Fullscreen badge overlay</i>"]
        OnboardWiz["🧙 OnboardingWizard.tsx<br/><i>6-step first-run setup</i>"]
        ApprovalMod["🔐 ApprovalModal.tsx<br/><i>Security authorization</i>"]
    end

    subgraph GraphSub ["Graph Sub-Components"]
        ExecNode["ExecutionNode.tsx<br/><i>Custom React Flow node<br/>Icon · Status · Duration</i>"]
        Inspector["InspectorDrawer.tsx<br/><i>Slide-in detail panel<br/>Thought · Observation</i>"]
    end

    subgraph Stores ["14 Zustand Stores"]
        direction LR
        S1["useExecutionStore"]
        S2["useChatStore"]
        S3["useGraphStore"]
        S4["usePetStore"]
        S5["useVoiceStore"]
        S6["useTimelineStore"]
        S7["useAttentionStore"]
        S8["useAgentStore"]
        S9["useContextStore"]
        S10["useModelStore"]
        S11["useOnboardingStore"]
        S12["usePersonalizationStore"]
        S13["usePrivacyStore"]
        S14["useProactiveStore"]
    end

    Main --> App
    App --> AppLayout
    App --> DictHUD
    App --> SomOvl
    AppLayout --> Sidebar
    AppLayout --> ErrorBound

    ErrorBound --> ChatView
    ErrorBound --> GraphView
    ErrorBound --> TimelineView
    ErrorBound --> AgentView
    ErrorBound --> ContextView
    ErrorBound --> ModelView
    ErrorBound --> MemoryView
    ErrorBound --> DiagView
    ErrorBound --> SettingsView

    ChatView --> ApprovalMod
    GraphView --> ExecNode
    GraphView --> Inspector

    S1 --> ChatView
    S2 --> ChatView
    S3 --> GraphView
    S4 --> Sidebar
    S5 --> DictHUD
    S6 --> TimelineView
    S7 --> DiagView
    S8 --> AgentView
    S9 --> ContextView
    S10 --> ModelView
    S13 --> SettingsView
    S14 --> ChatView
```

### Event Demuxing — How One Backend Event Updates Four Views

The central architectural innovation: `App.tsx` subscribes to `execution:event` once and routes each event to **four independent Zustand stores**, which each project the event into their own visual representation:

```mermaid
sequenceDiagram
    participant Backend as Rust Backend
    participant IPC as Tauri IPC
    participant App as App.tsx Demuxer
    participant Exec as useExecutionStore
    participant Chat as useChatStore
    participant Graph as useGraphStore
    participant Pet as usePetStore

    Backend->>IPC: Emit execution:event<br/>(e.g., StepCompleted)
    IPC->>App: Event payload delivered

    par Parallel Store Updates
        App->>Exec: processEvent(event)<br/>→ Update step status,<br/>active step ID
    and
        App->>Chat: processEvent(event)<br/>→ Update step card,<br/>add observation text
    and
        App->>Graph: processEvent(event)<br/>→ Mark node green,<br/>animate edge
    and
        App->>Pet: processEvent(event)<br/>→ Transition mood<br/>to "working"
    end
```

### Dagre Graph Layout Algorithm

When a plan is created, `useGraphStore` converts execution steps into a directed acyclic graph:

1. Create a **goal node** (input) from the user's goal
2. Create a **step node** for each `ExecutionStep` with tool metadata
3. Create **directed edges** following step dependencies (`control_flow` or `data_flow`)
4. Apply **Dagre layout** with `rankdir: 'TB'`, `nodesep: 35px`, `ranksep: 50px`
5. On completion, append a **result node** with the final answer and total duration

### Visual Node States

| Status | Border Color | Effect | Icon |
|:---|:---|:---|:---|
| Pending | Slate/Gray | None | Tool-specific |
| Executing | Blue | Pulsing `animate-pulse` | `Loader2` spinning |
| Success | Emerald green | Green glow | `CheckCircle2` |
| Failed | Rose/Red | Red glow + error badge | `AlertCircle` |
| Awaiting Approval | Amber | Amber pulse | `ShieldAlert` |

### Dual-Mode IPC Bridge

The frontend runs in two modes via `tauriBridge.ts`:

- **Desktop mode** (Tauri): Real IPC calls to `@tauri-apps/api/core` `invoke` and event `listen`
- **Browser dev mode**: Zero-crash mock engine that returns comprehensive fake data for all 54 commands

This enables frontend development without compiling Rust.

---

## 10. IPC Layer — 54 Commands & 8 Event Streams

### Command Catalog by Subsystem

```mermaid
graph LR
    subgraph IPC ["54 Tauri IPC Commands"]
        subgraph Exec ["Execution Engine (6)"]
            E1["start_execution"]
            E2["cancel_execution"]
            E3["approve_step"]
            E4["get_execution"]
            E5["get_execution_history"]
            E6["get_payload"]
        end

        subgraph Voice ["Voice & Dictation (12)"]
            V1["start_dictation"]
            V2["start_assistant"]
            V3["start_continuous_listening"]
            V4["stop_continuous_listening"]
            V5["stop_dictation"]
            V6["cancel_dictation"]
            V7["get_voice_state"]
            V8["get/add/remove_dictionary"]
            V9["get/update_language_profile"]
        end

        subgraph Activity ["Activity & Attention (4)"]
            A1["get_timeline_snapshot"]
            A2["clear_timeline"]
            A3["get_attention_diagnostics"]
            A4["set_attention_mode"]
        end

        subgraph Privacy ["Privacy & Onboarding (9)"]
            P1["get/update_privacy_policy"]
            P2["check_signal_access"]
            P3["resolve_feature_flags"]
            P4["validate_egress_payload"]
            P5["get/complete/reset_onboarding"]
            P6["get_environment_report"]
        end

        subgraph Context ["Context & Personalization (5)"]
            C1["get_context_snapshot"]
            C2["invalidate_context"]
            C3["get/update_personalization"]
            C4["set_app_style_mapping"]
        end

        subgraph Models ["Local Models (6)"]
            M1["list_models"]
            M2["get_model_status"]
            M3["set_active_model"]
            M4["warmup_model"]
            M5["download/cancel_model"]
        end

        subgraph Proactive ["Proactive & Pet (6)"]
            PR1["get/dismiss/accept_suggestion"]
            PR2["get_pet_state"]
            PR3["set_pet_mood"]
            PR4["set_pet_speech_bubble"]
        end

        subgraph System ["System & Agents (6)"]
            S1["get_system_stats"]
            S2["list_desktop_windows"]
            S3["get/save_app_settings"]
            S4["get_agent_sessions"]
            S5["detect_agent_installations"]
        end
    end

    style IPC fill:#0b0c10,stroke:#7c3aed,stroke-width:2px,color:#c5c6c7
```

### Event Streams

| Event | Payload | Frequency | Consumers |
|:---|:---|:---|:---|
| `execution:event` | `ExecutionEvent` (18 variants) | Per step lifecycle | ExecutionStore, ChatStore, GraphStore, PetStore |
| `voice:event` | `VoiceEvent` (9 variants) | Per audio chunk / transcript | VoiceStore |
| `activity:event` | `ActivityItem` | Per milestone (3s dedup) | TimelineStore |
| `attention:decision` | `AttentionDecision` (7 variants) | Per decision | AttentionStore |
| `pet:state` | `PetPresenceState` | Per mood change | ProactiveStore |
| `proactive:suggestions` | `ProactiveSuggestion[]` | Per suggestion batch | ProactiveStore |
| `models:download_progress` | `ModelDownloadProgress` | Per download chunk | ModelStore |
| `hotkey:trigger` | `{ action: string }` | Per F8/F9 press | App.tsx |

---

## 11. Storage Architecture

### SQLite Schema (WAL Mode)

```mermaid
erDiagram
    kv_store {
        TEXT key PK "Primary key"
        TEXT value "JSON or plain text"
        INTEGER updated_at "Unix timestamp ms"
    }

    execution_history {
        TEXT id PK "UUID v4"
        TEXT goal "User's original request"
        TEXT status "completed | failed | cancelled"
        INTEGER created_at_ms "Epoch milliseconds"
        INTEGER duration_ms "Total execution time"
        INTEGER step_count "Number of steps executed"
        BOOLEAN has_error "Any step failed"
        TEXT final_answer "Synthesized response"
    }

    memories {
        TEXT key PK "Semantic fact key"
        TEXT value "Fact content"
        INTEGER created_at_ms "Epoch milliseconds"
    }
```

### What's Stored in `kv_store`

| Key Pattern | Value | Purpose |
|:---|:---|:---|
| `llm.provider` | `"openai"` / `"ollama"` / `"claude"` / `"groq"` | Active LLM provider |
| `llm.model` | `"gpt-4o"` / `"llama3"` / etc. | Active model identifier |
| `llm.api_key` | Encrypted API key | Provider authentication |
| `voice.mode` | `"idle"` / `"dictation"` / `"command"` | Voice pipeline mode |
| `attention.mode` | `"normal"` / `"focused"` / `"silent"` / `"dnd"` | Attention policy |
| `privacy.*` | Boolean flags | Capability permissions |
| `onboarding.completed` | `"true"` / `"false"` | First-run status |
| `personalization.*` | JSON | Per-app casing profiles |

---

## 12. Security & Privacy Architecture

### Threat Model & Security Boundaries

```mermaid
flowchart TB
    subgraph Untrusted ["Untrusted Zone (Frontend)"]
        WebView["WebView2<br/><i>React frontend</i>"]
    end

    subgraph Boundary ["Security Boundary (IPC)"]
        TauriIPC["Tauri IPC<br/><i>Typed commands only</i>"]
    end

    subgraph Trusted ["Trusted Zone (Rust Backend)"]
        PrivGate["PrivacyGate"]
        SecretRedact["SecretRedactor<br/><i>Regex-based scanning</i>"]
        EgressPolicy["DataEgressPolicy<br/><i>Network boundary</i>"]
        ApprovalGate["Approval Gate<br/><i>User confirmation</i>"]
        ToolExec["Tool Execution<br/><i>All actions in Rust</i>"]
    end

    subgraph External ["External Network"]
        LLMApi["LLM API<br/><i>OpenAI / Claude / Groq</i>"]
        WebReq["Web Requests<br/><i>search / fetch</i>"]
    end

    subgraph Local ["Local Only"]
        Ollama["Ollama<br/><i>localhost:11434</i>"]
        Vosk["Vosk ASR<br/><i>Offline model</i>"]
        SQLiteDB["SQLite<br/><i>dex.db</i>"]
    end

    WebView -->|"Commands only"| TauriIPC
    TauriIPC --> PrivGate
    PrivGate --> ApprovalGate
    ApprovalGate --> ToolExec

    ToolExec -->|"Outbound data"| SecretRedact
    SecretRedact --> EgressPolicy
    EgressPolicy -->|"If cloud allowed"| LLMApi
    EgressPolicy -->|"If cloud allowed"| WebReq
    EgressPolicy -->|"Always allowed"| Ollama

    ToolExec --> Vosk
    ToolExec --> SQLiteDB

    style Untrusted fill:#431407,stroke:#f97316,color:#fed7aa
    style Boundary fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style Trusted fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style Local fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
```

### SecretRedactor Patterns

The `SecretRedactor` scans all outbound data for sensitive patterns before any network egress:

| Pattern | Example | Redaction |
|:---|:---|:---|
| OpenAI API keys | `sk-proj-abc123...` | `[REDACTED:OPENAI_KEY]` |
| Anthropic API keys | `sk-ant-abc123...` | `[REDACTED:ANTHROPIC_KEY]` |
| GitHub PAT/OAuth | `ghp_abc123...` / `gho_abc123...` | `[REDACTED:GITHUB_TOKEN]` |
| Google API keys | `AIzaSy...` | `[REDACTED:GOOGLE_KEY]` |
| AWS Access keys | `AKIA...` | `[REDACTED:AWS_KEY]` |
| Slack tokens | `xoxb-...` | `[REDACTED:SLACK_TOKEN]` |
| Private RSA/EC keys | `-----BEGIN PRIVATE KEY-----` | `[REDACTED:PRIVATE_KEY]` |
| Bearer tokens | `Bearer eyJ...` | `[REDACTED:BEARER_TOKEN]` |

### Privacy Capability Matrix

| Capability | Default | Effect When Disabled |
|:---|:---:|:---|
| `allow_audio_capture` | ✅ | Voice pipeline disabled entirely |
| `allow_screen_capture` | ✅ | Screenshots and VLM unavailable |
| `allow_window_title_inspection` | ✅ | Window titles shown as `[Protected Window]` |
| `allow_cloud_egress` | ✅ | Blocks all non-localhost network I/O |
| `allow_agent_observation` | ✅ | External agent monitoring disabled |
| `allow_clipboard_access` | ✅ | Text injection falls back to SendInput |
| `local_only_mode` | ❌ | Forces Ollama + Vosk only, zero egress |

---

## 13. Concurrency Model & Threading

Dex uses the Tokio multi-threaded async runtime for all backend concurrency. No shared mutable state is accessed without synchronization — all state is wrapped in `Arc<RwLock<T>>` or `Arc<Mutex<T>>` and injected via Tauri's `.manage()`.

### Background Task Architecture

```mermaid
flowchart TB
    subgraph TokioRuntime ["Tokio Multi-Threaded Async Runtime"]
        T1["Task 1<br/><b>ExecutionRuntime Event Bridge</b><br/><i>execution:event emission</i>"]
        T2["Task 2<br/><b>ActivityBus Milestone Distribution</b><br/><i>activity:event emission</i>"]
        T3["Task 3<br/><b>External Agent Polling Ticker</b><br/><i>Every 3 seconds</i>"]
        T4["Task 4<br/><b>Voice Pipeline VAD Ticker</b><br/><i>Every 100ms silence check</i>"]
        T5["Task 5<br/><b>Model Download Stream</b><br/><i>On-demand chunked download</i>"]
    end

    subgraph SharedState ["Thread-Safe Shared State (Arc)"]
        S1["Arc&lt;RwLock&lt;ExecutionRuntime&gt;&gt;"]
        S2["Arc&lt;Mutex&lt;VoicePipeline&gt;&gt;"]
        S3["Arc&lt;RwLock&lt;ActivityBus&gt;&gt;"]
        S4["Arc&lt;Mutex&lt;AgentMonitor&gt;&gt;"]
        S5["Arc&lt;RwLock&lt;PrivacyGate&gt;&gt;"]
        S6["Arc&lt;Mutex&lt;Database&gt;&gt;"]
        S7["Arc&lt;RwLock&lt;ContextEngine&gt;&gt;"]
        S8["Arc&lt;Mutex&lt;ProactiveEngine&gt;&gt;"]
    end

    subgraph TauriCommands ["Tauri Command Handlers (54)"]
        CMD["#[command] async fn<br/><i>Non-blocking handlers</i><br/><i>State&lt;AppState&gt; extractor</i>"]
    end

    T1 --> S1
    T2 --> S3
    T3 --> S4
    T4 --> S2
    T5 --> S6

    CMD --> S1
    CMD --> S2
    CMD --> S3
    CMD --> S5
    CMD --> S6
    CMD --> S7

    style TokioRuntime fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style SharedState fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style TauriCommands fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

### Key Concurrency Rules

| Rule | Enforcement |
|:---|:---|
| No blocking in command handlers | All I/O uses `tokio::spawn` or `async` functions |
| No shared mutable state without guards | All state behind `Arc<Mutex<T>>` or `Arc<RwLock<T>>` |
| No lock contention across subsystems | Each subsystem has its own independent lock |
| Event emission is non-blocking | Events use Tauri's async `emit()` which never blocks |
| Voice pipeline runs on dedicated thread | Audio capture callback runs on `cpal`'s audio thread |

---

## 14. LLM Configuration & Multi-Provider Support

Dex supports multiple LLM providers, enabling both cloud-based and fully local zero-egress operation:

```mermaid
flowchart LR
    subgraph LlmClient ["LlmClient (Unified Interface)"]
        Chat["chat(messages, tools)"]
        Stream["stream_chat(messages)"]
        Schema["get_schema()"]
    end

    subgraph Providers ["Supported Providers"]
        OpenAI["☁️ OpenAI<br/><i>gpt-4o, gpt-4o-mini</i><br/><i>api.openai.com</i>"]
        Claude["☁️ Anthropic Claude<br/><i>claude-3.5-sonnet</i><br/><i>api.anthropic.com</i>"]
        Groq["☁️ Groq<br/><i>llama-3.1-70b</i><br/><i>api.groq.com</i>"]
        Ollama["🏠 Ollama (Local)<br/><i>Any GGUF model</i><br/><i>localhost:11434</i>"]
    end

    Chat --> OpenAI
    Chat --> Claude
    Chat --> Groq
    Chat --> Ollama

    style Ollama fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style OpenAI fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Claude fill:#431407,stroke:#f97316,color:#fed7aa
    style Groq fill:#172554,stroke:#3b82f6,color:#bfdbfe
```

### Provider Configuration

| Provider | Config Key | Required Fields | Privacy Level |
|:---|:---|:---|:---|
| **OpenAI** | `llm.provider = "openai"` | `api_key`, `model` | ☁️ Cloud (data egress) |
| **Anthropic** | `llm.provider = "claude"` | `api_key`, `model` | ☁️ Cloud (data egress) |
| **Groq** | `llm.provider = "groq"` | `api_key`, `model` | ☁️ Cloud (data egress) |
| **Ollama** | `llm.provider = "ollama"` | `model`, `base_url` | 🏠 Local (zero egress) |

### System Prompt Architecture

The system prompt is dynamically constructed at runtime and includes:

1. **Persona description** — Dex's identity and behavioral guidelines
2. **Available tools** — Injected from `ToolRegistry.get_schema()` (OpenAI function-calling format)
3. **Active context** — Current foreground window, process name, Git branch/status from `ContextEngine`
4. **Personalization** — User's preferred casing mode for the active app
5. **Memory recall** — Relevant semantic memories from the `memories` table

This ensures the LLM always has the freshest system context for every request (~2000 tokens base).

---

## 15. First-Run Onboarding Wizard

On first launch, Dex presents a 6-step onboarding wizard that configures privacy, LLM provider, and hardware capabilities:

```mermaid
flowchart LR
    S1["Step 1<br/><b>Welcome</b><br/><i>Local-first guarantee<br/>Privacy commitment</i>"]
    S2["Step 2<br/><b>Privacy Gate</b><br/><i>Audio capture ✓<br/>Window titles ✓<br/>Agent awareness ✓<br/>Screen capture ✓</i>"]
    S3["Step 3<br/><b>AI Provider</b><br/><i>Select provider<br/>Live health badges:<br/>ready / degraded /<br/>unavailable</i>"]
    S4["Step 4<br/><b>Hardware Check</b><br/><i>Microphone test<br/>Offline autonomy<br/>verification</i>"]
    S5["Step 5<br/><b>Hotkeys</b><br/><i>F8 → Dictation<br/>F9 → Voice Assistant<br/>Overview & test</i>"]
    S6["Step 6<br/><b>Complete</b><br/><i>All subsystems<br/>initialized ✅</i>"]

    S1 --> S2 --> S3 --> S4 --> S5 --> S6

    style S1 fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style S2 fill:#431407,stroke:#f59e0b,color:#fed7aa
    style S3 fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style S4 fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style S5 fill:#1e293b,stroke:#06b6d4,color:#a5f3fc
    style S6 fill:#14532d,stroke:#10b981,color:#bbf7d0
```

The wizard writes all configuration to the `kv_store` SQLite table. Provider health is checked in real-time during step 3 (API endpoint reachability + key validation). The wizard can be re-triggered at any time from the Settings view.

---

## 16. Design System — Obsidian Glassmorphism

Dex's visual identity is built on the **Obsidian Glassmorphism** design system — a dark, translucent, depth-layered aesthetic:

### Color Palette

| Role | Color | Hex | Usage |
|:---|:---|:---|:---|
| Canvas Background | Deep Navy | `#0b0c10` | App-level background, full-window |
| Card Background | Dark Slate | `#11121c` — `#171827` | Panels, drawers, cards |
| Border Stroke | Subtle Gray | `#1e2030` — `#2b2d42` | Component borders |
| **Primary Accent** | Violet | `#8b5cf6` / `#7c3aed` | Agent actions, active states, links |
| **Voice Accent** | Cyan | `#06b6d4` / `#0891b2` | Dictation HUD, voice indicators |
| **SOM Accent** | Amber | `#f59e0b` / `#d97706` | Set-of-Mark badges, hands-free UI |
| **Success** | Emerald | `#10b981` / `#059669` | Completed steps, health indicators |
| **Error** | Rose | `#f43f5e` / `#e11d48` | Failed steps, security alerts |
| Primary Text | White 95% | `rgba(255,255,255,0.95)` | Headings, body text |
| Secondary Text | White 60% | `rgba(255,255,255,0.60)` | Captions, timestamps |

### Glassmorphism Properties

```css
/* Core glass panel */
backdrop-filter: blur(20px);
background: rgba(20, 20, 30, 0.85);
border: 1px solid rgba(255, 255, 255, 0.08);
```

### Typography

| Font | Weight | Usage |
|:---|:---|:---|
| **Inter** | 300–700 | All UI text, headings, body |
| **Fira Code** | 400–600 | Code blocks, terminal logs, monospaced data |

### Micro-Interactions

- **Hover transitions** — Border brightening (`hover:border-[#353852]`) with smooth 150ms ease
- **Pinging status dots** — Animated `animate-ping` for active indicators
- **Pulsating waveforms** — Real-time audio level visualization in Dictation HUD
- **Node glow effects** — Graph nodes emit colored glow shadows (`shadow-violet-600/30`)
- **Pet mood transitions** — Smooth interpolation between Null Wisp color palettes

---

## 17. Keyboard Shortcuts & Hotkeys

### Global Hotkeys (System-Wide)

These work even when Dex is not focused, registered via Windows native hooks:

| Shortcut | Action | Description |
|:---|:---|:---|
| **F8** | Toggle Dictation | Start/stop voice dictation mode |
| **F9** | Toggle Voice Assistant | Start/stop voice assistant (LLM-powered) |
| **Escape** | Cancel Active Voice | Cancel dictation or assistant if listening/transcribing |

### Window-Focus Shortcuts

These work when the Dex window is focused:

| Shortcut | Action |
|:---|:---|
| **Alt + V** | Toggle Dictation (alternative to F8) |
| **Ctrl + Shift + A** | Toggle Voice Assistant (alternative to F9) |
| **Enter** | Send message in chat input |
| **Shift + Enter** | New line in chat input |

---

## 18. Technology Stack

### Backend

| Technology | Version | Purpose |
|:---|:---|:---|
| [Rust](https://www.rust-lang.org/) | 2021 Edition | Native backend language |
| [Tauri](https://tauri.app/) | 2.5.1 | Desktop framework, IPC, WebView2 |
| [Tokio](https://tokio.rs/) | 1.45 | Async runtime (multi-threaded, full features) |
| [rusqlite](https://docs.rs/rusqlite/) | 0.35 | SQLite (bundled, WAL mode) |
| [windows-rs](https://docs.rs/windows/) | 0.58 | Win32 API (UIA, COM, GDI, DWM, Audio, Input, Shell) |
| [reqwest](https://docs.rs/reqwest/) | 0.12 | HTTP client (rustls TLS) |
| [sysinfo](https://docs.rs/sysinfo/) | 0.35 | System metrics (CPU, RAM, disk) |
| [cpal](https://docs.rs/cpal/) | 0.15 | Cross-platform audio I/O |
| [vosk](https://alphacephei.com/vosk/) | 0.3 | Local offline speech-to-text |
| [arboard](https://docs.rs/arboard/) | 3.4 | Clipboard access |
| [enigo](https://docs.rs/enigo/) | — | Synthetic keyboard/mouse input |
| [image](https://docs.rs/image/) | 0.25 | Image processing |
| [screenshots](https://docs.rs/screenshots/) | 0.8 | Multi-monitor screenshot capture |
| [regex](https://docs.rs/regex/) | 1.11 | Voice router pattern matching |
| [uuid](https://docs.rs/uuid/) | 1.16 | Unique identifiers |
| [chrono](https://docs.rs/chrono/) | 0.4 | Date/time handling |
| [zip](https://docs.rs/zip/) | 4.1 | Model archive extraction |

### Frontend

| Technology | Version | Purpose |
|:---|:---|:---|
| [React](https://react.dev/) | 19.1.0 | UI component library |
| [TypeScript](https://www.typescriptlang.org/) | 5.7 | Type-safe JavaScript |
| [Vite](https://vitejs.dev/) | 6.3.5 | Build tool & dev server |
| [Zustand](https://github.com/pmndrs/zustand) | 5.0.5 | Lightweight state management |
| [@xyflow/react](https://reactflow.dev/) | 12.8.2 | React Flow graph visualization |
| [Dagre](https://github.com/dagrejs/dagre) | 0.8.5 | Directed graph layout engine |
| [Tailwind CSS](https://tailwindcss.com/) | 4.1.8 | Utility-first styling |
| [Framer Motion](https://motion.dev/) | 12.12.2 | Animation library |
| [Lucide React](https://lucide.dev/) | 0.525.0 | Icon library |
| [react-markdown](https://github.com/remarkjs/react-markdown) | 10.1.0 | Markdown rendering |
| [clsx](https://github.com/lukeed/clsx) | 2.1.1 | Conditional CSS classes |
| [tailwind-merge](https://github.com/dcastil/tailwind-merge) | 3.0.2 | Tailwind class deduplication |

### Release Build Profile

```toml
[profile.release]
opt-level = 3        # Maximum optimization
lto = true           # Link-time optimization
codegen-units = 1    # Single codegen unit for best optimization
panic = "abort"      # Abort on panic (smaller binary)
strip = true         # Strip debug symbols
```

---

## 19. Project Structure

```
Dex/
├── 📄 README.md                    # This file
├── 📄 CHANGELOG.md                 # Version history (v0.1.0 → v0.3.0)
├── 📄 CONTRIBUTING.md              # Contribution guidelines & architecture rules
├── 📄 index.html                   # Vite entry HTML (dark theme, Inter + Fira Code fonts)
├── 📄 package.json                 # Frontend dependencies & scripts
├── 📄 tsconfig.json                # TypeScript configuration (strict, ES2022)
├── 📄 vite.config.ts               # Vite + Tailwind v4 + Tauri integration
│
├── 📁 src/                         # React 19 Frontend (52 source files)
│   ├── 📄 main.tsx                 # React root bootstrap
│   ├── 📄 App.tsx                  # Event demuxer, hotkey router, initializer
│   ├── 📁 layout/                  # App shell & navigation
│   │   ├── AppLayout.tsx           # Grid layout with sidebar + main + panels
│   │   └── Sidebar.tsx             # 9-tab navigation with pet card
│   ├── 📁 features/               # Feature-organized views
│   │   ├── 📁 chat/               # Chat interface + step cards + approval modal
│   │   ├── 📁 graph/              # React Flow execution graph + inspector
│   │   ├── 📁 pet/                # HTML5 Canvas Null Wisp companion
│   │   ├── 📁 voice/              # Dictation HUD + waveform
│   │   ├── 📁 som/                # Set-of-Mark badge overlay
│   │   ├── 📁 timeline/           # Activity milestone timeline
│   │   ├── 📁 attention/          # Attention diagnostics & mode selector
│   │   ├── 📁 agents/             # External agent monitor view
│   │   ├── 📁 context/            # Context inspector & casing config
│   │   ├── 📁 models/             # ASR model management
│   │   ├── 📁 memory/             # Semantic memory explorer
│   │   ├── 📁 onboarding/         # 6-step first-run wizard
│   │   ├── 📁 proactive/          # Proactive suggestion feed
│   │   └── 📁 settings/           # Settings & configuration
│   ├── 📁 stores/                 # 14 Zustand state stores
│   ├── 📁 services/               # Tauri IPC bridge + mock engine
│   ├── 📁 types/                  # 12 TypeScript type definition files
│   ├── 📁 components/             # Shared components (ErrorBoundary)
│   └── 📁 styles/                 # Global CSS + Tailwind v4 theme
│
├── 📁 src-tauri/                   # Rust Native Backend
│   ├── 📄 Cargo.toml              # Rust dependencies & release profile
│   ├── 📄 tauri.conf.json         # Tauri v2 config (window, bundle, CSP)
│   ├── 📄 build.rs                # Native library linking (Vosk DLLs)
│   ├── 📁 capabilities/           # Tauri permission capabilities
│   ├── 📁 lib/vosk/               # Vendored Vosk native libraries
│   └── 📁 src/                    # Rust source (14 modules)
│       ├── 📄 main.rs             # Tauri bootstrap & plugin registration
│       ├── 📄 lib.rs              # Module re-exports
│       ├── 📄 state.rs            # AppState (shared state container)
│       ├── 📁 voice/              # Wake word, ASR, dictation, router
│       ├── 📁 audio/              # WASAPI capture, playback, AEC
│       ├── 📁 perception/         # UIA, SOM, VLM
│       ├── 📁 execution/          # Runtime, coordinator, models
│       ├── 📁 tools/              # Registry + 11 tool implementation files
│       ├── 📁 llm/                # Client, providers, system prompt
│       ├── 📁 browser/            # Chrome native messaging bridge
│       ├── 📁 terminal/           # ConPTY multiplexer
│       ├── 📁 activity/           # Activity bus, agent monitor
│       ├── 📁 ambient/            # Attention policy, proactive engine
│       ├── 📁 context/            # Win32 context engine
│       ├── 📁 privacy/            # PrivacyGate, SecretRedactor
│       ├── 📁 storage/            # SQLite database, KV, memory
│       └── 📁 ipc/                # 54 commands + 8 event emitters
│
├── 📁 models/                      # Local ASR models (gitignored)
│   └── vosk-model-small-en-us-0.15/  # Vosk English model (~50MB)
│
├── 📁 scripts/                     # Build & security scripts
│   ├── check-secrets.ps1          # Pre-commit credential scanner
│   ├── install-git-hooks.ps1      # Git hook installer
│   ├── build-release.ps1          # Release build script (→ .msi)
│   └── setup-models.ps1           # ASR model downloader
│
├── 📁 docs/                        # 19 specification documents
│   ├── ARCHITECTURE.md            # System architecture (revision 5.0)
│   ├── BACKEND.md                 # Rust backend deep dive
│   ├── FRONTEND.md                # React frontend architecture
│   ├── IPC.md                     # Full IPC reference (revision 4.0)
│   ├── TOOLS.md                   # 36-tool catalog (revision 5.0)
│   ├── VOICE.md                   # Voice pipeline (revision 4.0)
│   ├── EXPANSION_PLAN.md          # v1.0 roadmap (6 pillars)
│   ├── SECURITY.md                # Security architecture (revision 4.0)
│   ├── ACTIVITY.md                # Activity bus & timeline
│   ├── STATUS.md                  # Verification milestone
│   ├── BASELINE.md                # Performance benchmarks
│   ├── AGENT_INTEGRATIONS.md      # External agent monitoring
│   ├── ATTENTION.md               # Attention policy states
│   ├── CONTEXT_ENGINE.md          # Win32 context & TTL cache
│   ├── EXECUTION_GRAPH.md         # Visual graph specification
│   ├── MIGRATION.md               # Egui → Tauri migration history
│   ├── MODELS_AND_HANDSFREE.md    # Model lifecycle & download
│   ├── PRIVACY.md                 # Capability permission matrix
│   ├── PROACTIVE_AND_PET.md       # Null Wisp & proactive system
│   └── 📁 archive/               # Legacy prototypes & walkthroughs
│
└── 📁 refrences/                   # Reference materials (gitignored)
    ├── MiniCPM-Desk-Pet/          # Desktop pet reference project
    ├── halfvoice/                 # Rust voice dictation reference
    └── art/cybercat/              # Art assets & theme configs
```

---

## 20. Quickstart & Development

### Prerequisites

| Requirement | Version | Purpose |
|:---|:---|:---|
| **Windows** | 10/11 x86_64 | Host operating system |
| **Node.js** | 20+ | Frontend build toolchain |
| **Rust** | 1.80+ (stable) | Backend compilation |
| **MSVC C++ Build Tools** | Latest | Native compilation dependencies |
| **WebView2** | Pre-installed on Win10/11 | Frontend rendering engine |

### Initial Setup

```powershell
# 1. Clone the repository
git clone https://github.com/Neutron-0/Dex.git
cd Dex

# 2. Install frontend dependencies
npm install

# 3. Download ASR models (Vosk + Porcupine wake word)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/setup-models.ps1

# 4. Install Git hooks for credential scanning
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-git-hooks.ps1
```

### Running in Development Mode

```powershell
# Launch desktop app with hot reload (Vite + Cargo watch)
npm run tauri dev
```

This starts:
- **Vite dev server** on `http://localhost:1420` (HMR on port 1421)
- **Cargo** rebuilds the Rust backend on file changes
- **WebView2** window opens with the React frontend

### Frontend-Only Development (No Rust Compilation)

```powershell
# Run just the Vite dev server — opens in browser with mock IPC
npm run dev
```

The `tauriBridge.ts` mock engine returns comprehensive fake data for all 54 commands, enabling full frontend development without compiling Rust.

---

## 21. Testing & Verification

### Automated Test Suites

```powershell
# Run all 19 Rust test suites (113 tests, 0 failures)
cd src-tauri
cargo test --jobs 2

# Verify frontend TypeScript compilation + production build
cd ..
npm run build

# Scan for credential leaks (pre-commit hook)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-secrets.ps1
```

### Test Suite Breakdown

| Test Suite | Tests | Coverage |
|:---|:---:|:---|
| `lib.rs` | 8 | Module integration |
| `activity_tests` | 5 | Activity bus dedup & normalization |
| `agent_tests` | 7 | External agent monitoring & detection |
| `browser_bridge_tests` | 4 | Chrome native messaging protocol |
| `conpty_terminal_tests` | 2 | ConPTY session lifecycle |
| `context_tests` | 8 | Win32 context engine & TTL cache |
| `developer_tools_tests` | 6 | File/code/git tools |
| `e2e_integration_tests` | 4 | Full execution pipeline |
| `engine_tests` | 2 | ReAct loop & plan generation |
| `model_tests` | 6 | Model lifecycle & download |
| `privacy_tests` | 12 | SecretRedactor patterns & egress policy |
| `proactive_tests` | 5 | Proactive engine & pet mood FSM |
| `smart_dictation_tests` | 11 | Formatting, casing, punctuation |
| `storage_tests` | 3 | SQLite CRUD & WAL mode |
| `uia_som_tests` | 2 | UIA tree extraction & SOM badges |
| `uia_som_tools_tests` | 4 | SOM tool dispatch & DPI normalization |
| `vlm_perception_tests` | 2 | VLM grounding & description |
| `voice_assistant_tests` | 11 | Voice pipeline end-to-end |
| `voice_tests` | 7 | ASR engine & wake word |
| `wakeword_aec_tests` | 4 | AEC & barge-in detection |

### Performance Benchmarks

| Metric | Value | Ceiling |
|:---|:---|:---|
| Idle CPU | < 0.5% | Parked worker threads, 3s agent poll |
| Idle RAM | 55–78 MB | < 120 MB |
| Voice router match | < 0.05 ms | Regex compilation cached |
| Win32 context snapshot | 0.8–2.5 ms | TTL cached < 0.01 ms |
| Secret redaction | < 0.02 ms | Per-payload scan |
| Cancellation responsiveness | < 5 ms | Tokio task abort |
| UIA tree extraction | 0–15 ms | Depends on window complexity |
| Wake word detection | < 5 ms | Porcupine engine |
| `cargo check` | ~1.65s | Incremental builds |
| `cargo test` (all) | ~0.75s | 113 tests |
| Frontend build | ~13.9s | Vite production bundle |

---

## 22. Build & Release

```powershell
# Build production release (.msi installer)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-release.ps1
```

This runs:
1. `npm run build` — TypeScript compilation + Vite production bundle
2. `cargo tauri build --release` — Optimized Rust binary with LTO
3. Outputs `.msi` installer in `src-tauri/target/release/bundle/msi/`

### Tauri Window Configuration

| Setting | Value |
|:---|:---|
| Title | "Dex — Ambient Assistant" |
| Dimensions | 1280 × 860 (min 960 × 640) |
| Decorations | System default (decorated) |
| Resizable | Yes |
| Centered | Yes |
| Identifier | `com.dex.desktop` |
| Bundle Icon | 32×32, 128×128, 128×128@2x, .ico |

---

## 23. Roadmap — Dex v1.0

### Six Architectural Pillars

```mermaid
graph TB
    subgraph Pillars ["Dex v1.0 — Six Architectural Pillars"]
        P1["🔭 Pillar 1<br/><b>Multimodal Vision</b><br/><i>DXGI 60fps capture<br/>MiniCPM-V 2.6 INT4<br/>Dynamic ROI tracking</i>"]
        P2["♿ Pillar 2<br/><b>OS Accessibility</b><br/><i>IUIAutomation5 COM<br/>Direct pattern invocation<br/>0ms programmatic actuation</i>"]
        P3["🔌 Pillar 3<br/><b>MCP Ecosystem</b><br/><i>Dual-role MCP Hub<br/>JSON-RPC 2.0 export<br/>GitHub / Docker / DB</i>"]
        P4["🤖 Pillar 4<br/><b>Multi-Agent Mesh</b><br/><i>Sub-agent delegation<br/>Planner / Coder / Critic<br/>IDE coordination</i>"]
        P5["🧠 Pillar 5<br/><b>Zero-Cloud Intelligence</b><br/><i>llama.cpp / wgpu runtime<br/>Model tiering:<br/>T1 < 20ms / T2 < 150ms /<br/>T3 < 500ms</i>"]
        P6["✨ Pillar 6<br/><b>Spatial Companion</b><br/><i>Transparent overlay window<br/>Neural TTS (Piper/Kokoro)<br/>Phoneme-matched animation</i>"]
    end

    style P1 fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style P2 fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style P3 fill:#431407,stroke:#f97316,color:#fed7aa
    style P4 fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style P5 fill:#1e293b,stroke:#06b6d4,color:#a5f3fc
    style P6 fill:#4a044e,stroke:#d946ef,color:#f5d0fe
```

### Phased Delivery

| Phase | Focus | Key Deliverables |
|:---|:---|:---|
| **Phase 1** | Dev & Audio Tools | Terminal streaming sandbox, AST-aware refactoring (tree-sitter), Git manager (git2) |
| **Phase 2** | Vision & Multimodal | DXGI Desktop Duplication, local VLM (MiniCPM-V), DirectX screen OCR |
| **Phase 3** | OS Accessibility & UIA | Full IUIAutomation5 actuator, semantic clipboard history |
| **Phase 4** | MCP & Multi-Agent | MCP JSON-RPC hub, sub-agent delegation, IDE coordination |
| **Phase 5** | Spatial Companion | Transparent overlay, offline neural TTS, phoneme animation |

---

## 24. Version History

| Version | Date | Highlights |
|:---|:---|:---|
| **v0.3.0** | Current | Ambient intelligence, activity timeline, attention modes, proactive pet mood, external agent monitoring (Cursor & Claude Code), privacy gate, onboarding wizard, 14 Zustand stores, 113 tests |
| **v0.2.0** | 2026-08-23 | **Major architecture transformation**: Migrated from Rust/egui to Tauri v2 + React 19 + TypeScript. Introduced ReAct execution engine, visual execution graph (React Flow + Dagre), unified Tool trait registry with approval gates, strongly typed IPC event bus, HTML5 Canvas Null Wisp renderer |
| **v0.1.3** | 2026-08-11 | Published to GitHub (Neutron-0/Dex), excluded vendored references via `.gitignore`, documentation rework |
| **v0.1.2** | 2026-08-11 | Null Wisp character recreation with violet flame silhouette and glowing lavender-white eyes |
| **v0.1.0** | 2026-08-11 | Initial prototype — Native Win32 desktop pet in Rust/egui, SAPI TTS, Vosk speech-to-text |

See [CHANGELOG.md](CHANGELOG.md) for full details.

---

## 25. Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for full guidelines. Key architectural rules:

1. **Rust is the Execution Authority** — Never put execution, planning, or tool dispatch logic in React components.
2. **One Engine, Multiple Projections** — Never fork separate execution logic for Chat, Graph, or Pet.
3. **The Graph is a Projection** — React Flow visualizes execution; it does not drive state.
4. **Strong Typing for IPC** — Never use `any` for execution payloads; maintain strict Rust ↔ TypeScript parity.
5. **No UI Blocking** — All async operations run on Tokio tasks; never block Tauri command threads.

### Quality Gates

```powershell
cargo test          # All 113 tests must pass
cargo check         # Zero compiler warnings
npm run build       # Clean TypeScript + Vite build
scripts/check-secrets.ps1  # Zero credential leaks
```

---

## 26. Documentation Hub

| Document | Description |
|:---|:---|
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | System architecture, topology, execution state machine (rev 5.0) |
| [BACKEND.md](docs/BACKEND.md) | Rust backend, Tokio threading, SQLite schema, module layout |
| [FRONTEND.md](docs/FRONTEND.md) | React 19 architecture, Zustand stores, Dagre layout, UI hierarchy |
| [IPC.md](docs/IPC.md) | Full IPC catalog — 54 commands & 8 event streams (rev 4.0) |
| [TOOLS.md](docs/TOOLS.md) | 36-tool catalog, Tool trait, approval gating (rev 5.0) |
| [VOICE.md](docs/VOICE.md) | Audio pipeline, WASAPI, VAD, ASR, smart formatting (rev 4.0) |
| [EXPANSION_PLAN.md](docs/EXPANSION_PLAN.md) | v1.0 roadmap — 6 pillars, 12 tools, 5 phases |
| [SECURITY.md](docs/SECURITY.md) | PrivacyGate, SecretRedactor, DataEgressPolicy (rev 4.0) |
| [ACTIVITY.md](docs/ACTIVITY.md) | Activity bus, 3000ms dedup, 500-item timeline |
| [STATUS.md](docs/STATUS.md) | 14/14 subsystems verified, 113 tests, 0 failures |
| [BASELINE.md](docs/BASELINE.md) | Performance benchmarks across 11 phases |
| [AGENT_INTEGRATIONS.md](docs/AGENT_INTEGRATIONS.md) | Cursor & Claude Code non-invasive monitoring |
| [ATTENTION.md](docs/ATTENTION.md) | Attention policy state machine (4 modes) |
| [CONTEXT_ENGINE.md](docs/CONTEXT_ENGINE.md) | Win32 foreground detection, 5000ms TTL cache |
| [EXECUTION_GRAPH.md](docs/EXECUTION_GRAPH.md) | React Flow visual graph specification |
| [MIGRATION.md](docs/MIGRATION.md) | Egui 0.31 → Tauri v2 migration history |
| [MODELS_AND_HANDSFREE.md](docs/MODELS_AND_HANDSFREE.md) | Local model lifecycle & streaming download |
| [PRIVACY.md](docs/PRIVACY.md) | Capability permission decision matrix |
| [PROACTIVE_AND_PET.md](docs/PROACTIVE_AND_PET.md) | Null Wisp mood FSM & 60s cooldown suggestions |

---

## 27. Research References & Acknowledgments

Dex's architecture is grounded in published research and builds upon outstanding open-source projects:

### Research Papers

| Paper | Relevance to Dex |
|:---|:---|
| [Set-of-Mark Visual Prompting for GPT-4V](https://arxiv.org/abs/2310.11441) | Foundations for the SOM numbered badge overlay system — visual prompting with numbered markers for hands-free GUI interaction |
| [ReAct: Synergizing Reasoning and Acting in Language Models](https://arxiv.org/abs/2210.03629) | Core agent architecture — the ReAct loop of Reason (think) → Act (use tool) → Observe (read result) → Decide |

### Key Dependencies & Acknowledgments

| Project | Role in Dex |
|:---|:---|
| [Tauri](https://tauri.app/) | Desktop framework providing native Rust backend + WebView2 frontend |
| [Vosk](https://alphacephei.com/vosk/) | Local offline speech recognition engine (Alpha Cephei) |
| [Porcupine](https://picovoice.ai/platform/porcupine/) | Wake word detection engine (Picovoice) |
| [React Flow / xyflow](https://reactflow.dev/) | Graph visualization library for the execution DAG |
| [Dagre](https://github.com/dagrejs/dagre) | Directed graph layout algorithm |
| [windows-rs](https://github.com/microsoft/windows-rs) | Rust bindings for Windows APIs (Microsoft) |
| [Zustand](https://github.com/pmndrs/zustand) | Lightweight React state management |
| [Tailwind CSS](https://tailwindcss.com/) | Utility-first CSS framework |

### Reference Implementations (Local, Not Shipped)

The `refrences/` directory (gitignored) contains studied reference projects that informed Dex's design:

- **[MiniCPM-Desk-Pet](https://github.com/)** — Desktop pet powered by MiniCPM-V vision-language model with `llama.cpp` sidecar
- **[halfvoice](https://github.com/aimingeye/halfvoice)** — Full Rust system-wide offline voice dictation using `whisper.cpp`

---

## 28. License

Dex is licensed under the **MIT License**. See [LICENSE](LICENSE) for details.

By contributing to Dex, you agree that your contributions will be licensed under the same terms.

---

<p align="center">
  <sub>Built with 🦀 Rust + ⚛️ React + 🔮 Ambient Intelligence</sub><br/>
  <sub>Dex v0.3.0 — 113 Tests · 14 Subsystems · 36 Tools · 54 IPC Commands · 8 Event Streams · Zero Credential Leaks</sub>
</p>

