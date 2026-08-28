# Dex — Ambient AI Desktop Agent

> **A native Windows ambient AI agent whose character is the interface, whose execution engine is the core system, and whose visual execution graph exposes what the agent is doing, why it is doing it, and what happens next.**

---

## 1. System Topology & Architecture

Dex is architected under a **Single Authoritative Execution Engine with Multiple Reactive Projections** model. Every user intent, keyboard shortcut, and speech utterance is processed by the deterministic Rust core and synchronized in real time across four interactive frontend projections.

```mermaid
graph TB
    subgraph UserInputs ["User Inputs & Hardware Peripherals"]
        User["👤 User"]
        Mic["🎙️ WASAPI Microphone"]
        Hotkeys["⌨️ Global Hotkeys (F8 / F9)"]
        WindowsOS["🪟 Windows Desktop & Shell"]
    end

    subgraph RustBackend ["Tauri v2 Native Rust Backend (src-tauri/src/)"]
        subgraph VoiceSubsystem ["Voice & Smart Dictation"]
            AudioVAD["VAD & Stream Resampler (16kHz)"]
            ASR["Vosk / Whisper ASR Engine"]
            SmartDictation["Smart Dictation Formatter"]
            VoiceRouter["Deterministic Regex Voice Router (<0.05ms)"]
            TextInjector["Text Injector (Clipboard / Unicode Input)"]
        end

        subgraph CoreEngine ["Authoritative Execution Core"]
            ExecRuntime["ExecutionRuntime (Master Coordinator)"]
            LlmEngine["LlmClient (OpenAI / Ollama / Claude / Groq)"]
            Planner["ReAct Multi-Step Planner & Replanner"]
            Executor["Step Dispatcher & Approval Gate"]
            ToolReg["ToolRegistry (15 Native Tools)"]
        end

        subgraph AmbientSubsystem ["Ambient & Context Intelligence"]
            AgentMon["External Agent Monitor (Cursor / Claude Code)"]
            ActBus["Activity Bus (Milestone Normalizer & Dedup)"]
            AttPolicy["Attention Policy (DND / Focus / Silent / Normal)"]
            Proactive["Proactive Engine (Suggestions & Pet Mood)"]
            CtxEngine["Context Engine (Win32 Foreground & Git State)"]
            PrivGate["PrivacyGate & DataEgressPolicy (Redaction)"]
        end

        subgraph StorageSubsystem ["Durable SQLite Storage Layer"]
            SQLite[("SQLite Embedded Database (dex.db)")]
            KVStore["kv_store (Settings & Status)"]
            ExecHist["execution_history (ACID Runs)"]
            MemStore["memories (Semantic Facts)"]
        end
    end

    subgraph IPC ["Tauri v2 Typed IPC Layer"]
        IPCBridge["54 Invocable Commands + 6 Event Broadcast Streams"]
    end

    subgraph Frontend ["React 19 Frontend Projections (src/)"]
        AppRoot["App.tsx & AppLayout"]
        ChatStore["useChatStore (Transcript & Cards)"]
        GraphStore["useGraphStore (React Flow Topology)"]
        PetStore["usePetStore (Null Wisp Canvas Vector)"]
        VoiceStore["useVoiceStore (Live Dictation HUD)"]
        ActivityStore["useActivityStore (Milestone Timeline)"]
        DiagStore["useAttentionStore (Diagnostics & DND)"]
    end

    User -->|Voice / PTT| Mic
    User -->|Global Hotkeys| Hotkeys
    User -->|Text Prompt| ChatStore

    Mic --> AudioVAD --> ASR --> SmartDictation --> TextInjector --> WindowsOS
    ASR --> VoiceRouter

    VoiceRouter -->|Direct Match| ToolReg
    VoiceRouter -->|Complex / Fallback| ExecRuntime
    Hotkeys -->|hotkey:trigger| AppRoot

    ExecRuntime <--> LlmEngine
    ExecRuntime <--> Planner
    ExecRuntime <--> Executor
    Executor <--> ToolReg
    ToolReg <--> WindowsOS

    ExecRuntime <--> SQLite
    SQLite --- KVStore
    SQLite --- ExecHist
    SQLite --- MemStore

    AgentMon --> ActBus
    ExecRuntime --> ActBus
    ActBus --> AttPolicy --> DiagStore
    ActBus --> Proactive --> PetStore
    ActBus --> ActivityStore

    ExecRuntime -->|execution:event| IPCBridge
    AudioVAD -->|voice:event| IPCBridge
    Proactive -->|proactive:suggestions| IPCBridge

    IPCBridge --> ChatStore
    IPCBridge --> GraphStore
    IPCBridge --> PetStore
    IPCBridge --> VoiceStore
```

---

## 2. End-to-End User Interaction Flow

```mermaid
sequenceDiagram
    autonumber
    actor User as User
    participant Hotkey as Global Shortcut (F8 / F9)
    participant Voice as Voice & Audio Pipeline
    participant Router as Regex Voice Router
    participant Engine as ExecutionRuntime (ReAct)
    participant Tools as ToolRegistry & Win32
    participant IPC as Tauri Event Stream
    participant UI as React 19 Frontend

    alt Voice Dictation Mode (F8)
        User->>Hotkey: Press F8 (System-wide)
        Hotkey->>Voice: Start Dictation Session
        User->>Voice: Speak ("Hello world scratch that Testing Dex")
        Voice->>Voice: VAD Audio Segmentation -> Vosk ASR
        Voice->>Voice: Smart Formatting (Filler Removal, Backtracking)
        Voice->>Tools: Clipboard Paste (Instant 0ms Injection)
        Tools->>User: Text Inserted into Active Target Window
    else Voice Assistant or Chat Mode (F9 / UI)
        User->>Hotkey: Press F9 or Type in Chat
        User->>Voice: "Check my system memory and list active windows"
        Voice->>Router: Fast Regex Matching
        Router->>Engine: Fallback to Multi-Step Planner
        Engine->>Engine: LlmClient / Local Planner Decomposes into 2 Steps
        Engine->>IPC: Emit PlanCreated (v1)
        IPC->>UI: Render React Flow Graph Nodes & Chat Step Cards
        Engine->>Tools: Step 1: Execute get_system_stats
        Tools-->>Engine: SystemStats (CPU: 12%, RAM: 58%)
        Engine->>IPC: Emit ToolCompleted (Step 1)
        IPC->>UI: Graph Node 1 turns Green (Success)
        Engine->>Tools: Step 2: Execute list_windows
        Tools-->>Engine: WindowInfo (VS Code, Chrome, Terminal)
        Engine->>IPC: Emit ToolCompleted (Step 2)
        IPC->>UI: Graph Node 2 turns Green (Success)
        Engine->>Engine: Synthesize Final Human Summary
        Engine->>IPC: Emit ExecutionCompleted
        IPC->>UI: Display Final Answer & Reactive Pet Mood (Happy)
    end
```

---

## 3. Core Features & Capabilities

1. **Autonomous Multi-Step ReAct Engine**: Understands complex user goals, formulates versioned step-by-step plans with explicit dependencies, and dynamically replans upon encountering errors.
2. **Durable SQLite Persistence**: ACID persistence for configuration key-values, historical execution runs, and semantic long-term memory via embedded SQLite (`dex.db`).
3. **Smart Voice Dictation & Text Injection**: Real-time speech-to-text with filler word removal, spoken punctuation translation, developer casing (`camelCase`, `snake_case`), inline backspacing corrections (*"scratch that"*), and instant clipboard text insertion.
4. **Native Windows Automation**: Enumerate, focus, minimize, and restore application windows; query kernel CPU/RAM/Battery metrics; capture screen buffers; explore filesystems safely.
5. **System-Wide Ambient Hotkeys & Tray**: Global hotkeys (`F8` for Dictation, `F9` for Assistant) with native background system tray minimization and instant restoration.
6. **External Coding Agent Awareness**: Passive, non-invasive log tailing and session tracking for Cursor and Claude Code.
7. **Proactive Desktop Companion**: Living vector-rendered **Null Wisp** companion displaying dynamic mood states and contextual speech bubble suggestions.
8. **Privacy-Hardened Egress Gate**: Fine-grained capability checks for audio and screen capture, paired with zero-secret outbound payload redaction (`SecretRedactor`).

---

## 4. Technology Stack

- **Desktop Container**: [Tauri 2.0](https://tauri.app/) (Rust 1.80+ & WebView2)
- **Frontend Architecture**: [React 19](https://react.dev/), [TypeScript 5.7](https://www.typescriptlang.org/), [Vite 6](https://vitejs.dev/)
- **State Management**: [Zustand 5](https://github.com/pmndrs/zustand)
- **Visual Graph Rendering**: [@xyflow/react](https://reactflow.dev/) (React Flow v12) with [Dagre](https://github.com/dagrejs/dagre) layout engine
- **Styling**: [Tailwind CSS v4](https://tailwindcss.com/) (Obsidian glassmorphism theme)
- **Native Backend**: Rust 2021 with `windows-rs`, `tokio`, `rusqlite`, `sysinfo`, `cpal`, `vosk`, `reqwest`, `arboard`, `zip`

---

## 5. Quickstart & Testing

### Prerequisites
- Windows 10/11 x86_64
- [Node.js 20+](https://nodejs.org/) & [Rust 1.80+](https://rustup.rs/)
- Visual Studio C++ Build Tools

### Running in Development Mode
```powershell
# Install frontend dependencies
npm install

# Launch desktop app with hot reload
npm run tauri dev

# Or launch browser preview mode only
npm run dev
```

### Running the Test Suites
```powershell
# Run all 88 Rust unit & integration test suites
cd src-tauri
cargo test

# Build frontend bundle
npm run build
```

---

## 6. Documentation Hub

- [System Architecture](docs/ARCHITECTURE.md)
- [Rust Backend & Execution Engine](docs/BACKEND.md)
- [Frontend Projections & Stores](docs/FRONTEND.md)
- [Tauri IPC Reference (54 Commands & Events)](docs/IPC.md)
- [Native Tool System & Developer Guide](docs/TOOLS.md)
- [Voice Foundation & Smart Dictation](docs/VOICE.md)
- [Expansion Roadmap (v1.0 & Beyond)](docs/EXPANSION_PLAN.md)
- [Security & Privacy Architecture](docs/SECURITY.md)
- [Activity Timeline & Attention Management](docs/ACTIVITY.md)
