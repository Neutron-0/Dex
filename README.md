# Dex — The Ultimate Zero-Touch Desktop AI Assistant & Hands-Free Computing OS

> **A native Windows ambient AI agent whose character is the interface, whose execution engine is the core operating system, and whose visual execution graph exposes what the agent is doing, why it is doing it, and what happens next.**

---

## 1. System Topology & Architecture

Dex is architected under a **Single Authoritative Execution Engine with Multiple Reactive Projections** model. Every voice command, always-on wake word, Set-of-Mark visual coordinate, DOM action, and terminal session is coordinated deterministically by the native Rust core and projected in real time across four interactive frontend views.

```mermaid
graph TB
    subgraph UserInputs ["User Inputs & Hardware Peripherals"]
        User["👤 User (Hands-Free Voice / PTT)"]
        Mic["🎙️ WASAPI Audio + AEC (Acoustic Echo Cancellation)"]
        Hotkeys["⌨️ Global Hotkeys (F8 Dictate / F9 Assistant)"]
        Screen["🖥️ Multi-Monitor Displays & DPI Scaling"]
        WindowsOS["🪟 Windows OS (Win32 & UI Automation COM)"]
    end

    subgraph RustBackend ["Tauri v2 Native Rust Backend (src-tauri/src/)"]
        subgraph VoiceSubsystem ["Voice & Audio Pipeline"]
            AudioAEC["AEC & Barge-In Audio Processor (16kHz)"]
            WakeWord["Porcupine / Sherpa-ONNX Wake-Word Engine"]
            ASR["Vosk / Whisper ASR Engine"]
            SmartDictation["Smart Dictation Formatter & Case Normalizer"]
            VoiceRouter["Deterministic Regex Voice Router (<0.05ms)"]
            VoiceTextEdit["Voice Text Editor (Select / Replace / Indent)"]
        end

        subgraph PerceptionSubsystem ["Perception & Actuation Engine"]
            UIAEngine["Windows UIA Tree Extractor (0-15ms)"]
            SomGrid["Set-of-Mark (SOM) Numbered Visual Overlay"]
            DpiNorm["Multi-Monitor DPI Normalizer (0..65535)"]
            VlmEngine["Dual-Path VLM Perception & Grounding"]
            BrowserBridge["Chrome Native Messaging DOM Bridge"]
            ConPty["ConPTY Interactive Terminal Multiplexer"]
        end

        subgraph CoreEngine ["Authoritative Execution Core"]
            ExecRuntime["ExecutionRuntime (Master Coordinator)"]
            LlmEngine["LlmClient (OpenAI / Ollama / Claude / Groq)"]
            Planner["ReAct Multi-Step Planner & Replanner"]
            Executor["Step Dispatcher & Approval Gate"]
            ToolReg["ToolRegistry (36 Native Tools)"]
        end

        subgraph AmbientSubsystem ["Ambient & Context Intelligence"]
            AgentMon["External Agent Monitor (Cursor / Claude Code)"]
            ActBus["Activity Bus (Milestone Normalizer & Dedup)"]
            AttPolicy["Attention Policy (DND / Focus / Silent / Normal)"]
            Proactive["Proactive Perception & Pet Mood Engine"]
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
        IPCBridge["54 Invocable Commands + 8 Event Streams"]
    end

    subgraph Frontend ["React 19 Frontend Projections (src/)"]
        AppRoot["App.tsx & AppLayout"]
        ChatStore["useChatStore (Transcript & Step Cards)"]
        GraphStore["useGraphStore (React Flow Topology)"]
        PetStore["usePetStore (Null Wisp Canvas Vector)"]
        VoiceStore["useVoiceStore (Live Dictation & SOM HUD)"]
        ActivityStore["useActivityStore (Milestone Timeline)"]
        DiagStore["useAttentionStore (Diagnostics & DND)"]
    end

    User -->|Hands-Free Voice / Wake Word| Mic
    User -->|Global Hotkeys| Hotkeys
    User -->|Text Prompt| ChatStore

    Mic --> AudioAEC --> WakeWord --> ASR --> SmartDictation --> WindowsOS
    ASR --> VoiceRouter
    ASR --> VoiceTextEdit

    VoiceRouter -->|Direct 0-ms Match| ToolReg
    VoiceRouter -->|Complex / Multi-Step| ExecRuntime

    ExecRuntime <--> LlmEngine
    ExecRuntime <--> Planner
    ExecRuntime <--> Executor
    Executor <--> ToolReg

    ToolReg <--> UIAEngine
    ToolReg <--> SomGrid
    ToolReg <--> DpiNorm
    ToolReg <--> VlmEngine
    ToolReg <--> BrowserBridge
    ToolReg <--> ConPty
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
    AudioAEC -->|voice:event| IPCBridge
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
    actor User as User (Hands-Free)
    participant Mic as Microphone & AEC Filter
    participant Wake as Wake Word Engine ("Hey Dex")
    participant Voice as ASR & Smart Dictation
    participant SOM as Set-of-Mark Visual Grid
    participant Engine as ExecutionRuntime (ReAct)
    participant Tools as ToolRegistry (36 Native Tools)
    participant IPC as Tauri Event Stream
    participant UI as React 19 Frontend

    alt Hands-Free Voice Command ("Hey Dex, click number 14")
        User->>Mic: "Hey Dex, show numbers"
        Mic->>Wake: Detect Wake Word (<5ms)
        Wake->>Voice: Activate Hands-Free Command Stream
        Voice->>SOM: Generate Badges from Windows UIA Tree
        SOM->>UI: Render Numbered Badge Overlay (1..N)
        User->>Mic: "Click 14"
        Voice->>Tools: Dispatch click_som_number(14)
        Tools->>Tools: DPI Normalized Win32 Mouse Click
        Tools->>UI: Dismiss Number Badges
    else Interactive Terminal / Browser Agent
        User->>Mic: "Open PowerShell and run tests on Dex"
        Voice->>Engine: Fallback to Multi-Step Planner
        Engine->>Engine: Formulate Execution Plan (v1)
        Engine->>IPC: Emit PlanCreated Event
        IPC->>UI: Render React Flow Graph Nodes & Execution Cards
        Engine->>Tools: Step 1: terminal_create_session("powershell")
        Tools-->>Engine: Session Created ("term_1001")
        Engine->>Tools: Step 2: terminal_send_input("cargo test")
        Tools-->>Engine: Command Dispatched to ConPTY
        Engine->>Tools: Step 3: terminal_read_output("term_1001")
        Tools-->>Engine: "test result: ok. 110 passed"
        Engine->>Engine: Synthesize Final Summary
        Engine->>IPC: Emit ExecutionCompleted Event
        IPC->>UI: Graph Nodes turn Green (Success) & Pet Mood (Happy)
    end
```

---

## 3. Core Features & Native Tools (36 Tools)

Dex provides 36 native tools organized across 7 categories:

| Category | Native Tools | Description |
| :--- | :--- | :--- |
| **System & Windows** | `system_stats`, `list_windows`, `focus_window`, `type_text`, `active_context`, `execute_terminal`, `snap_window`, `control_hardware_setting` | Window management, window snapping (left/right/maximize/minimize), hardware controls (volume/mute/brightness), and kernel CPU/RAM metrics. |
| **Interactive Terminal** | `terminal_create_session`, `terminal_send_input`, `terminal_read_output`, `terminal_close_session` | Persistent ConPTY pseudo-console shell multiplexer with zero-dependency ANSI escape stripping. |
| **Set-of-Mark & Screen** | `take_screenshot`, `show_som_numbers`, `click_som_number` | Numbered interactive badge overlays for hands-free spoken clicking ("Click 12"). |
| **Windows UI Automation** | `find_ui_element`, `ui_automation_actuator`, `dump_window_accessibility_tree` | Direct COM accessibility tree traversal and element pattern actuation (Invoke, Toggle, Value, Selection). |
| **Perception & VLM** | `vlm_visual_ground`, `vlm_describe_screen` | Dual-path perception coordinator (Local SLM + Cloud VLM visual grounding) with DPI-aware coordinate mapping. |
| **Browser Automation** | `browser_dom_inspect`, `browser_actuate`, `browser_tabs` | Chrome Native Messaging bridge + DOM tree inspector for tab switching, clicking, typing, scrolling, and evaluation. |
| **Files & Code** | `read_file`, `write_file`, `list_directory`, `search_files`, `code_edit`, `apply_patch`, `git_status` | Local filesystem operations and precision code editing with duplicate-match guards. |
| **Voice Text Manipulation**| `voice_text_edit` | Spoken text manipulation: replace text, delete lines, insert, indent, and casing transform. |
| **Web & Memory** | `web_search`, `fetch_url`, `remember`, `recall`, `list_memories` | DuckDuckGo search, HTTP fetch, and long-term semantic SQLite memory store. |

---

## 4. Technology Stack

- **Desktop Framework**: [Tauri 2.0](https://tauri.app/) (Rust 2021 + WebView2)
- **Frontend Architecture**: [React 19](https://react.dev/), [TypeScript 5.7](https://www.typescriptlang.org/), [Vite 6](https://vitejs.dev/)
- **State Management**: [Zustand 5](https://github.com/pmndrs/zustand)
- **Visual Graph Rendering**: [@xyflow/react](https://reactflow.dev/) (React Flow v12) with [Dagre](https://github.com/dagrejs/dagre) layout engine
- **Styling**: [Tailwind CSS v4](https://tailwindcss.com/) (Obsidian glassmorphism theme)
- **Native Backend**: Rust with `windows-rs`, `tokio`, `rusqlite`, `sysinfo`, `cpal`, `vosk`, `reqwest`, `arboard`, `zip`

---

## 5. Quickstart & Verification

### Prerequisites
- Windows 10/11 x86_64
- [Node.js 20+](https://nodejs.org/) & [Rust 1.80+](https://rustup.rs/)
- Visual Studio C++ Build Tools

### Running in Development Mode
```powershell
# Install dependencies
npm install

# Launch desktop app with hot reload
npm run tauri dev
```

### Running All Automated Test Suites
```powershell
# Run all 19 test suites across the Rust core (112 tests, 0 failures)
cd src-tauri
cargo test --jobs 2

# Verify frontend build
cd ..
npm run build

# Verify zero credential leaks
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-secrets.ps1
```

---

## 6. Documentation Hub

- [System Architecture](docs/ARCHITECTURE.md)
- [Rust Backend & Execution Engine](docs/BACKEND.md)
- [Frontend Projections & Stores](docs/FRONTEND.md)
- [Tauri IPC Reference (54 Commands & Events)](docs/IPC.md)
- [Native Tool System & Developer Guide](docs/TOOLS.md)
- [Voice Foundation & Smart Dictation](docs/VOICE.md)
- [Hands-Free Zero-Touch Computing Expansion Plan](docs/EXPANSION_PLAN.md)
- [Security & Privacy Architecture](docs/SECURITY.md)
- [Activity Timeline & Attention Management](docs/ACTIVITY.md)
- [Status & Verification Milestone](docs/STATUS.md)
