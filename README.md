# Dex— Native Ambient AI Desktop Agent & Zero-Touch Computing OS

> **A native Windows ambient AI agent whose living character is the interface, whose execution engine is the core operating system, and whose visual execution graph exposes what the agent is doing, why it is doing it, and what happens next.**

<p align="center">
  <a href="https://github.com/Neutron-0/Dex/actions/workflows/windows-ci.yml"><img src="https://github.com/Neutron-0/Dex/actions/workflows/windows-ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Neutron-0/Dex/releases/latest"><img src="https://img.shields.io/github/v/release/Neutron-0/Dex" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Neutron-0/Dex" alt="License"></a>
</p>

<p align="center">
  <strong>Rust 2021 + Tauri 2 + React 19 + TypeScript</strong> · local-first · offline-capable voice · visible execution with human approvals
</p>

---

## Current status — Dec 2026 overhaul

- **Cyber Cat is Dex's character.** All 19 supplied GIFs (blue accents
  recoloured orange, original timings) drive the desktop pet and sidebar:
  idle, thinking, conducting, working, juggling, building, carrying,
  sweeping, notification, happy, error, annoying, dragging, sleeping +
  5 mini variants. Every clip maps to a real assistant state — see
  [docs/CYBER_CAT.md](docs/CYBER_CAT.md). Settings shows the full pack
  in a labeled gallery.
- **Providers validate for real.** Paste a key → Dex authenticates against
  the provider's model endpoint, discovers the live catalogue with verified
  capabilities (chat/reasoning/tools/ASR/TTS/vision/embeddings), and lets
  you assign models per role (primary, reasoning, fast, research, vision,
  speech recognition, provider TTS, embeddings). Keys are DPAPI-encrypted
  at rest. See [docs/FEATURE_AUDIT.md](docs/FEATURE_AUDIT.md) §A.
- **Voice:** local Piper neural TTS (offline, free) or Edge Neural, selected
  in Settings → Voice with audition preview. Only assistant *responses* are
  spoken — progress narration stays visual. Groq Whisper handles cloud
  transcription when assigned and privacy policy allows; Vosk is offline ASR.
- **Quick test without installing:** grab the NSIS installer from
  [GitHub Releases](https://github.com/Neutron-0/Dex/releases/latest)
  (per-user install, no admin prompt; MSI also available for managed
  deployments). Developers can instead run `npm run release:installer`
  locally — see [docs/PRODUCTION.md](docs/PRODUCTION.md). The portable
  root `dex.exe` needs `libvosk.dll`, `libgcc_s_seh-1.dll`,
  `libstdc++-6.dll` and `libwinpthread-1.dll` next to it.

---

## Table of Contents

- [1. Philosophy & Core Paradigm](#1-philosophy--core-paradigm)
- [2. High-Level System Architecture](#2-high-level-system-architecture)
- [3. Multi-Window Desktop Topology](#3-multi-window-desktop-topology)
- [4. Detailed Layer-by-Layer Architecture](#4-detailed-layer-by-layer-architecture)
- [5. Execution Engine & ReAct Agent Loop](#5-execution-engine--react-agent-loop)
- [6. LLM Client, Dual-Model Routing & Multi-Provider Support](#6-llm-client-dual-model-routing--multi-provider-support)
- [7. Voice & Audio Pipeline](#7-voice--audio-pipeline)
- [8. Multi-Tier ASR — Resilient Speech Recognition](#8-multi-tier-asr--resilient-speech-recognition)
- [9. Deterministic Voice Router & Spoken Hotkeys](#9-deterministic-voice-router--spoken-hotkeys)
- [10. Perception & Actuation Engine](#10-perception--actuation-engine)
- [11. Native Tool System (49 Tools)](#11-native-tool-system-46-tools)
- [12. Self-Engineering Skills Engine](#12-self-engineering-skills-engine)
- [13. Autonomous Web Research](#13-autonomous-web-research)
- [14. Ambient Intelligence & Living Character](#14-ambient-intelligence--living-character)
- [15. Neural TTS & Voice Readout](#15-neural-tts--voice-readout)
- [16. Frontend Architecture & Reactive Projections](#16-frontend-architecture--reactive-projections)
- [17. IPC Layer — 95 Commands & 11 Event Streams](#17-ipc-layer--95-commands--11-event-streams)
- [18. Storage Architecture](#18-storage-architecture)
- [19. Security & Privacy Architecture](#19-security--privacy-architecture)
- [20. Concurrency Model & Threading](#20-concurrency-model--threading)
- [21. First-Run Onboarding Wizard](#21-first-run-onboarding-wizard)
- [22. Design System — Obsidian Glassmorphism](#22-design-system--obsidian-glassmorphism)
- [23. Keyboard Shortcuts & Hotkeys](#23-keyboard-shortcuts--hotkeys)
- [24. Technology Stack](#24-technology-stack)
- [25. Project Structure](#25-project-structure)
- [26. Quickstart & Development](#26-quickstart--development)
- [27. Testing & Verification](#27-testing--verification)
- [28. Build & Release](#28-build--release)
- [29. Roadmap — Dex v1.0](#29-roadmap--dex-v10)
- [30. Version History](#30-version-history)
- [31. Contributing](#31-contributing)
- [32. Documentation Hub](#32-documentation-hub)
- [33. Research References & Acknowledgments](#33-research-references--acknowledgments)
- [34. License](#34-license)

---

## 1. Philosophy & Core Paradigm

Dex operates under the **Single Authoritative Execution Engine with Multiple Reactive Projections** paradigm:

- **One source of truth**: The Rust backend is the sole authority for all execution state, tool dispatch, voice processing, skills execution, and system interaction. No execution logic lives in the frontend.
- **Multiple projections**: The React frontend renders four synchronized visual projections of the same backend state — Chat Transcript, Execution Graph, Activity Timeline, and the Living Null Wisp Companion — each consuming the same event stream but presenting it differently.
- **The character IS the interface**: Dex is not a chatbot with a mascot. The Null Wisp is a living ambient companion whose mood, animations, and speech bubbles are driven by real execution state — it thinks when planning, works when executing, celebrates on success, and dims on failure.
- **Self-engineering**: Dex can write, debug, and persist its own executable skill scripts, reducing future LLM latency to zero for learned tasks.

```mermaid
graph LR
    subgraph BackendTruth ["🦀 Rust Backend — Single Source of Truth"]
        EE["Execution Engine<br/><i>ReAct Agent Loop</i>"]
        VP["Voice Pipeline<br/><i>Multi-Tier ASR</i>"]
        TS["Tool System<br/><i>40 Native Tools</i>"]
        SK["Skills Engine<br/><i>Self-Engineering</i>"]
        AB["Activity Bus<br/><i>Ambient Intelligence</i>"]
        WR["Web Research<br/><i>Deep Research</i>"]
    end

    subgraph IPC ["Tauri IPC — 95 Commands · 11 Event Streams"]
        Events["execution:event<br/>voice:event<br/>activity:event<br/>pet:state<br/>hotkey:trigger<br/>proactive:suggestions<br/>attention:decision<br/>models:download_progress<br/>overlay:badges<br/>overlay:highlight<br/>overlay:point"]
    end

    subgraph FrontendProjections ["⚛️ React Frontend — 4 Reactive Projections + Widget"]
        Chat["💬 Chat Transcript"]
        Graph["🔀 Execution Graph"]
        Timeline["📊 Activity Timeline"]
        Pet["🐾 Living Null Wisp"]
        Widget["🪟 Floating Widget"]
    end

    EE --> Events
    VP --> Events
    TS --> Events
    SK --> Events
    AB --> Events
    Events --> Chat
    Events --> Graph
    Events --> Timeline
    Events --> Pet
    Events --> Widget

    style BackendTruth fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style IPC fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style FrontendProjections fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

---

## 2. High-Level System Architecture

```mermaid
graph TB
    subgraph WindowsOS ["Windows 10/11 Host"]
        WASAPI["WASAPI<br/>Audio 48kHz"]
        Win32["Win32 API<br/>UIA COM"]
        HK["Global Hotkeys<br/>F8 · F9 · Alt+V · Alt+A"]
        Tray["System Tray<br/>Left-click toggle"]
    end

    subgraph RustBackend ["Rust Backend (Tokio Async Runtime)"]
        subgraph VoiceSubsystem ["Voice & Speech"]
            AEC["AEC Filter"]
            VAD["VAD -45dB<br/>600ms hangover"]
            WW["Wake Word<br/>Hey Dex"]
            MultiASR["Multi-Tier ASR<br/>Groq → OpenAI → Vosk"]
            SmartFmt["Smart Dictation<br/>Casing · Punctuation"]
            Router["Voice Router<br/>Deterministic + LLM"]
            NativeTTS["Native TTS<br/>SAPI / Edge"]
        end

        subgraph PerceptionSubsystem ["Perception & Actuation"]
            UIA["UIA Tree<br/>IUIAutomation5"]
            SOM["Set-of-Mark<br/>Numbered Badges"]
            DPI["DPI Normalizer<br/>Multi-Monitor"]
            VLM["VLM Engine<br/>Visual Grounding"]
            BrowserBridge["Chrome Bridge<br/>DOM Accessibility"]
            ConPTY["ConPTY Mux<br/>Terminal Sessions"]
        end

        subgraph CoreEngine ["Execution Engine"]
            Planner["Planner<br/>ReAct + Deterministic"]
            AgentLoop["Agent Loop<br/>Reason → Act → Observe"]
            Executor["Step Executor<br/>Tool Dispatch"]
            LLM["LLM Client<br/>6 Providers · Dual-Model"]
        end

        subgraph ToolSystem ["Tool System (49 Tools)"]
            SysTools["System · Windows · Screen"]
            FileTools["Files · Code · Git"]
            WebTools["Web Search · Fetch · Deep Research"]
            SkillTools["Execute Skill · Self-Engineer"]
            MemTools["Remember · Recall · List"]
        end

        subgraph SkillsEngine ["Skills Engine"]
            SkillMgr["SkillManager<br/>8 Presets + Custom"]
            ScriptExec["PowerShell · Python · Node · Batch"]
            SelfEngineer["Self-Engineering<br/>LLM → Test → Auto-Debug"]
        end

        subgraph AmbientSubsystem ["Ambient Intelligence"]
            ActBus["Activity Bus<br/>Broadcast Channel"]
            ActDedup["Deduplicator<br/>3000ms Window"]
            ActNorm["Normalizer<br/>Event → Milestone"]
            TimelineStore["Timeline<br/>500-item Bounded"]
            AttPolicy["Attention Policy<br/>4 Modes"]
            ProactiveEng["Proactive Engine<br/>60s Cooldown"]
            PetFSM["Pet Mood FSM<br/>6 States"]
        end

        subgraph DataSubsystem ["Data & Privacy"]
            SQLite["SQLite WAL<br/>kv_store · history · memories"]
            Privacy["PrivacyGate<br/>SecretRedactor · EgressPolicy"]
            Context["Context Engine<br/>Win32 FG · Git · 5s TTL"]
            Personalization["Per-App Casing<br/>Style Profiles"]
        end

        subgraph AgentMonitor ["Agent Monitor"]
            CursorMon["Cursor IDE<br/>Telemetry Logs"]
            ClaudeMon["Claude Code<br/>State Files"]
        end

        subgraph WebResearch ["Web Research"]
            DDG["DuckDuckGo<br/>Structured + Lite + API"]
            Bing["Bing HTML<br/>Fallback"]
            DeepRes["Deep Research<br/>Concurrent Scrape → LLM Synthesis"]
        end

        subgraph LocalBridge ["Local REST Bridge"]
            REST["127.0.0.1:32123<br/>Local API Server"]
        end
    end

    subgraph TauriIPC ["Tauri IPC Bridge"]
        Cmds["95 Typed Commands"]
        Evts["11 Event Streams"]
    end

    subgraph ReactFrontend ["React 19 Frontend (WebView2)"]
        subgraph Windows3 ["3 Tauri Windows"]
            WidgetWin["Widget Window<br/>260×320 Frameless<br/>Always-on-top"]
            MainWin["Main Dashboard<br/>1280×860 Decorated<br/>Initially hidden"]
            OverlayWin["SOM Overlay<br/>Fullscreen Transparent<br/>Click-through"]
        end

        subgraph Stores ["15 Zustand Stores"]
            ExecS["executionStore"]
            ChatS["chatStore"]
            GraphS["graphStore"]
            PetS["petStore"]
            VoiceS["voiceStore"]
            SkillsS["skillsStore"]
            Other["+ 10 more"]
        end

        subgraph Views ["17 Feature Views"]
            ChatV["Chat · Graph · Pet · Timeline"]
            ToolV["Skills · Settings · Memory · Models"]
            MonV["Agents · Attention · Context · Proactive"]
            FloatV["FloatingWidget · SomOverlay · DictationHUD · Onboarding"]
        end
    end

    WASAPI --> AEC --> VAD --> WW --> MultiASR --> SmartFmt --> Router
    Win32 --> UIA
    Win32 --> SOM
    HK --> TauriIPC
    Tray --> WidgetWin

    Router --> Planner
    Router --> Executor
    Planner --> LLM
    AgentLoop --> Executor
    Executor --> ToolSystem
    ToolSystem --> SkillsEngine
    ToolSystem --> WebResearch

    CoreEngine --> TauriIPC
    VoiceSubsystem --> TauriIPC
    AmbientSubsystem --> TauriIPC
    TauriIPC --> Stores
    Stores --> Views

    style WindowsOS fill:#431407,stroke:#f97316,color:#fed7aa
    style RustBackend fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style TauriIPC fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style ReactFrontend fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

---

## 3. Multi-Window Desktop Topology

Dex runs as a **3-window native desktop application** plus a system tray icon. This is a key architectural change from single-window apps:

```mermaid
graph TB
    subgraph Desktop ["Windows Desktop"]
        subgraph WidgetWindow ["Widget Window (Primary)"]
            WConf["Label: widget<br/>260×320px · Frameless<br/>Transparent · Always-on-top<br/>Visible on launch"]
            WContent["Floating Pet Companion<br/>Quick chat input<br/>Voice toggle · Status bar"]
        end

        subgraph MainWindow ["Dashboard Window (On-Demand)"]
            MConf["Label: main<br/>1280×860px · Decorated<br/>Hidden by default<br/>Opened from tray or widget"]
            MContent["Full Chat · Execution Graph<br/>Timeline · Settings · Skills<br/>Memory · Models · Agents"]
        end

        subgraph OverlayWindow ["SOM Overlay (On-Demand)"]
            OConf["Label: overlay<br/>Fullscreen · Frameless<br/>Transparent · Always-on-top<br/>Click-through · Hidden"]
            OContent["Set-of-Mark numbered badges<br/>Rendered over all UI elements<br/>Hands-free interaction target"]
        end

        subgraph SysTray ["System Tray"]
            TrayIcon["Dex Icon<br/>Left-click: toggle widget<br/>Right-click: menu"]
            TrayMenu["Show Assistant Widget<br/>Open Full Dashboard<br/>Quit Dex"]
        end
    end

    TrayIcon -->|"Left click"| WidgetWindow
    TrayMenu -->|"Show Dashboard"| MainWindow
    TrayMenu -->|"Show Widget"| WidgetWindow

    style WidgetWindow fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style MainWindow fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style OverlayWindow fill:#431407,stroke:#f97316,color:#fed7aa
    style SysTray fill:#172554,stroke:#3b82f6,color:#bfdbfe
```

| Window | Label | Size | Decorations | Transparent | Always-on-Top | Default Visibility |
|:---|:---|:---|:---|:---|:---|:---|
| **Floating Widget** | `widget` | 260×320 | None (frameless) | ✅ | ✅ | Visible |
| **Dashboard** | `main` | 1280×860 (min 960×640) | Standard title bar | ❌ | ❌ | Hidden |
| **SOM Overlay** | `overlay` | Fullscreen | None (frameless) | ✅ | ✅ | Hidden |

---

## 4. Detailed Layer-by-Layer Architecture

```mermaid
graph TB
    subgraph Layer5 ["Layer 5 — Windows OS Interface"]
        WASAPI5["WASAPI Audio"]
        Win32_5["Win32 API · COM · UIA"]
        GS5["Global Shortcuts<br/>F8 · F9 · Alt+V · Alt+A · Ctrl+Shift+A"]
        Tray5["System Tray"]
        ShellEx["ShellExecuteW<br/>App Launcher"]
    end

    subgraph Layer4 ["Layer 4 — Rust Native Subsystems"]
        Voice4["voice/<br/>pipeline · router · vad · aec<br/>wakeword · conversational<br/>smart_dictation · commands<br/>asr/multi · asr/vosk · asr/cloud_whisper"]
        Percept4["native/<br/>win32 · web · overlay_events<br/>local_bridge"]
        Browser4["terminal/<br/>conpty · session"]
        Skills4["skills/<br/>SkillManager · presets<br/>manifest · execution"]
    end

    subgraph Layer3 ["Layer 3 — Execution & Intelligence"]
        Engine3["engine/<br/>runtime · planner · executor<br/>agent_loop · llm · router<br/>events · state"]
        Tools3["tools/<br/>40 Tool implementations<br/>registry · definitions"]
        Ambient3["activity/ · agents/<br/>attention/ · proactive/<br/>context/ · personalization/"]
    end

    subgraph Layer2 ["Layer 2 — Data & Security"]
        Storage2["storage/<br/>SQLite WAL · kv_store<br/>execution_history · memories"]
        Privacy2["privacy/<br/>PrivacyGate · SecretRedactor<br/>DataEgressPolicy · FeatureFlags"]
        State2["state/<br/>AppSettings · ProviderConfig<br/>Multi-role model routing"]
        Onboard2["onboarding/<br/>OnboardingManager<br/>diagnostics · report"]
    end

    subgraph Layer1 ["Layer 1 — IPC & Frontend"]
        IPC1["commands/<br/>71 Tauri #[command] handlers<br/>13 command modules"]
        React1["React 19 · 15 Zustand stores<br/>17 feature views · 3 windows<br/>TTS · Web Speech · ErrorBoundary"]
    end

    Layer5 --> Layer4
    Layer4 --> Layer3
    Layer3 --> Layer2
    Layer2 --> Layer1

    style Layer5 fill:#431407,stroke:#f97316,color:#fed7aa
    style Layer4 fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Layer3 fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style Layer2 fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style Layer1 fill:#4a044e,stroke:#d946ef,color:#f5d0fe
```

---

## 5. Execution Engine & ReAct Agent Loop

The core execution system implements a Reason → Act → Observe agent loop:

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Planning: User message or voice command
    Planning --> Executing: Plan generated (multi-step)
    Planning --> DeterministicDispatch: Pattern matched (single action)
    DeterministicDispatch --> Idle: Instant execution (<1ms)

    Executing --> WaitingApproval: Dangerous tool (requires_approval)
    WaitingApproval --> Executing: User approved
    WaitingApproval --> Executing: User rejected (step cancelled)

    Executing --> ToolRunning: Tool dispatched
    ToolRunning --> Observing: Tool returned result
    Observing --> Reasoning: Feed result back to LLM
    Reasoning --> Executing: LLM chose next tool
    Reasoning --> Completed: LLM produced final answer
    Reasoning --> Replanning: Unexpected failure

    Replanning --> Executing: Recovery plan generated
    Replanning --> Failed: Max retries exceeded

    Executing --> Completed: All steps finished
    Executing --> Failed: Unrecoverable error
    Executing --> Cancelled: User cancellation

    Completed --> Idle
    Failed --> Idle
    Cancelled --> Idle
```

### Agent Loop Architecture

```mermaid
sequenceDiagram
    participant User
    participant Router as Voice Router
    participant Planner
    participant LLM as LLM Client
    participant AgentLoop as Agent Loop
    participant Registry as Tool Registry (40)
    participant Tool as Native Tool
    participant Frontend

    User->>Router: Voice or text input
    alt Deterministic Pattern Match
        Router->>Registry: Direct tool dispatch (<1ms)
        Registry->>Tool: Execute
        Tool-->>Frontend: Result via IPC event
    else LLM Planning Required
        Router->>Planner: Route to execution engine
        Planner->>LLM: Generate multi-step plan
        LLM-->>Planner: Plan with tool calls
        Planner->>AgentLoop: Start agent loop

        loop ReAct Cycle
            AgentLoop->>LLM: Reason (with observations)
            LLM-->>AgentLoop: Action (tool_call or final_answer)
            alt Tool Call
                AgentLoop->>Registry: Dispatch tool
                Registry->>Tool: Execute with args
                Tool-->>AgentLoop: Observation (result)
                AgentLoop->>Frontend: Step progress event
            else Final Answer
                AgentLoop->>Frontend: Completion event
            end
        end
    end
```

### Replanning on Failure

When a step fails, the planner evaluates the failure mode and generates a recovery:

```mermaid
flowchart TB
    StepFail["Step Failed<br/><i>Tool returned error</i>"]
    StepFail --> Analyze["Analyze Failure Mode"]
    Analyze --> Diagnostic["Generate Diagnostic Step<br/><i>Gather more context</i>"]
    Analyze --> Fallback["Generate Fallback Step<br/><i>Alternative approach</i>"]
    Analyze --> Skip["Skip Step<br/><i>Non-critical failure</i>"]
    Analyze --> Abort["Abort Execution<br/><i>Unrecoverable</i>"]

    Diagnostic --> Resume["Resume Agent Loop"]
    Fallback --> Resume
    Skip --> Resume
    Abort --> Failed["Mark Execution Failed"]

    style StepFail fill:#431407,stroke:#f97316,color:#fed7aa
    style Resume fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style Failed fill:#7f1d1d,stroke:#ef4444,color:#fecaca
```

---

## 6. LLM Client, Dual-Model Routing & Multi-Provider Support

Dex supports **6 LLM providers** with intelligent dual-model routing — light models for conversational queries, heavy models for complex planning and tool use:

```mermaid
flowchart LR
    subgraph Input ["User Input Analysis"]
        Classify["TaskIntensity Classifier"]
        Light["Light<br/><i>Conversational, simple Q&A</i>"]
        Heavy["Heavy<br/><i>Planning, tools, code gen</i>"]
    end

    subgraph Roles ["Model Role Resolution"]
        Default["Default Model<br/><i>Primary planning & tools</i>"]
        Script["Script Model<br/><i>Skill engineering</i>"]
        Vision["Vision Model<br/><i>VLM perception</i>"]
        Research["Research Model<br/><i>Deep research synthesis</i>"]
    end

    subgraph Providers ["6 Supported Providers"]
        Groq["☁️ Groq<br/><i>llama-3.3-70b-versatile</i><br/><i>compound-beta</i>"]
        Grok["☁️ Grok (xAI)<br/><i>grok-2</i><br/><i>grok-3-mini</i>"]
        OpenAI["☁️ OpenAI<br/><i>gpt-4o · gpt-4o-mini</i>"]
        Claude["☁️ Anthropic<br/><i>claude-3.5-sonnet</i>"]
        Gemini["☁️ Google Gemini<br/><i>gemini-2.0-flash</i>"]
        Ollama["🏠 Ollama (Local)<br/><i>Any GGUF model</i><br/><i>Zero data egress</i>"]
    end

    Classify --> Light
    Classify --> Heavy
    Light --> Default
    Heavy --> Default
    Heavy --> Script
    Heavy --> Vision
    Heavy --> Research

    Default --> Groq
    Default --> Grok
    Default --> OpenAI
    Default --> Claude
    Default --> Gemini
    Default --> Ollama

    style Groq fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style Grok fill:#431407,stroke:#f97316,color:#fed7aa
    style OpenAI fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Claude fill:#4a044e,stroke:#d946ef,color:#f5d0fe
    style Gemini fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style Ollama fill:#14532d,stroke:#10b981,color:#bbf7d0
```

### Provider Configuration

| Provider | Config Key | Default Model | Endpoint | Privacy Level |
|:---|:---|:---|:---|:---|
| **Groq** | `provider = "groq"` | `llama-3.3-70b-versatile` | `api.groq.com` | ☁️ Cloud |
| **Grok (xAI)** | `provider = "grok"` | `grok-2` | `api.x.ai` | ☁️ Cloud |
| **OpenAI** | `provider = "openai"` | `gpt-4o` | `api.openai.com` | ☁️ Cloud |
| **Anthropic** | `provider = "claude"` | `claude-3.5-sonnet` | `api.anthropic.com` | ☁️ Cloud |
| **Gemini** | `provider = "gemini"` | `gemini-2.0-flash` | `generativelanguage.googleapis.com` | ☁️ Cloud |
| **Ollama** | `provider = "ollama"` | Any local model | `localhost:11434` | 🏠 Local (zero egress) |

### Dual-Model Routing

The `LlmClient` supports 4 model roles that can be independently configured:

| Role | Purpose | Example |
|:---|:---|:---|
| **Default** | Primary planning, tool dispatch, execution | `llama-3.3-70b-versatile` |
| **Script** | Skill code generation and repair | `grok-2` or same as default |
| **Vision** | VLM visual grounding and screen description | Vision-capable model |
| **Research** | Deep research synthesis | High-context model |

### System Prompt Architecture

The system prompt is dynamically constructed at runtime with:

1. **Persona description** — Dex's identity and behavioral guidelines
2. **Available tools** — Injected from `ToolRegistry::get_schema()` (OpenAI function-calling format, all 40 tools)
3. **Active context** — Foreground window, process name, Git branch/status from `ContextEngine`
4. **Personalization** — User's preferred casing mode for the active app
5. **Memory recall** — Relevant semantic memories from the `memories` SQLite table

---

## 7. Voice & Audio Pipeline

```mermaid
flowchart LR
    subgraph AudioCapture ["Audio Capture"]
        WASAPI["WASAPI<br/>48kHz Stereo"]
        Resample["Resample<br/>48kHz → 16kHz Mono"]
    end

    subgraph PreProcessing ["Pre-Processing"]
        AEC["AEC Filter<br/><i>NLMS FIR Adaptive</i><br/><i>Speaker echo subtraction</i>"]
        VAD["VAD Engine<br/><i>-45dB threshold</i><br/><i>600ms hangover</i><br/><i>40ms tick interval</i>"]
    end

    subgraph WakeWord ["Wake Word Detection"]
        WW["Wake Word Engine<br/><i>Hey Dex / Dex</i><br/><i>RMS · ZCR · Spectral scoring</i><br/><i><5ms latency</i>"]
    end

    subgraph ASR ["Multi-Tier ASR"]
        MultiASR["MultiAsrEngine<br/><i>Groq Whisper → OpenAI Whisper → Vosk</i>"]
    end

    subgraph SmartDictation ["Smart Dictation"]
        Filler["Filler Removal<br/><i>um, uh, like, you know</i>"]
        Punct["Spoken Punctuation<br/><i>period → . | comma → ,</i>"]
        Case["Context-Aware Casing<br/><i>camelCase · snake_case · PascalCase</i>"]
        Dict["Personal Dictionary<br/><i>Domain-specific terms</i>"]
        Commands["Backtracking<br/><i>scratch that · correct X to Y</i>"]
    end

    subgraph Output ["Output"]
        Router["Voice Router<br/><i>Regex → Deterministic</i><br/><i>Complex → LLM Planner</i>"]
        Inject["Text Injection<br/><i>Clipboard + Win32 Ctrl+V</i>"]
    end

    WASAPI --> Resample --> AEC --> VAD --> WW --> MultiASR
    MultiASR --> Filler --> Punct --> Case --> Dict --> Commands
    Commands -->|"Assistant mode"| Router
    Commands -->|"Dictation mode"| Inject

    style AudioCapture fill:#431407,stroke:#f97316,color:#fed7aa
    style PreProcessing fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style ASR fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style SmartDictation fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style Output fill:#4a044e,stroke:#d946ef,color:#f5d0fe
```

### Voice Pipeline Performance Metrics

| Phase | Latency | Notes |
|:---|:---|:---|
| WASAPI capture | ~10ms | 48kHz stereo ring buffer |
| Resample 48→16kHz | ~1ms | Linear interpolation |
| AEC subtraction | ~0.5ms | NLMS FIR adaptive filter |
| VAD decision | ~0.1ms | Per-frame dB + hangover |
| Wake word detection | <5ms | RMS + ZCR + spectral scoring |
| Vosk ASR (offline) | ~200ms | Local Kaldi model |
| Groq Whisper (cloud) | ~500ms | HTTP multipart upload |
| Smart dictation | <2ms | Regex + dictionary lookup |
| Voice router | <0.05ms | Deterministic pattern match |

---

## 8. Multi-Tier ASR — Resilient Speech Recognition

A key innovation is the `MultiAsrEngine` — a resilient fallback chain ensuring speech recognition always works:

```mermaid
flowchart TB
    Audio["16kHz Mono PCM Audio Buffer"]

    Audio --> CloudCheck{"Cloud ASR<br/>configured?"}
    CloudCheck -->|"Groq API key present"| GroqWhisper["Tier 1: Groq Whisper<br/><i>whisper-large-v3-turbo</i><br/><i>~500ms · Highest accuracy</i>"]
    CloudCheck -->|"OpenAI API key present"| OpenAIWhisper["Tier 2: OpenAI Whisper<br/><i>whisper-1</i><br/><i>~800ms · High accuracy</i>"]
    CloudCheck -->|"No cloud keys"| Vosk

    GroqWhisper -->|"Success"| Result["Transcription Result"]
    GroqWhisper -->|"Failure / Timeout"| OpenAIWhisper
    OpenAIWhisper -->|"Success"| Result
    OpenAIWhisper -->|"Failure / Timeout"| Vosk

    Vosk["Tier 3: Vosk Offline<br/><i>Kaldi model (50MB)</i><br/><i>~200ms · Good accuracy</i><br/><i>Zero network required</i>"]
    Vosk -->|"Success"| Result

    WebSpeech["Tier 4: Web Speech API<br/><i>Browser-native</i><br/><i>Free · No API key</i><br/><i>Frontend fallback</i>"]

    Result --> SmartDictation["Smart Dictation Pipeline"]

    style GroqWhisper fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style OpenAIWhisper fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Vosk fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style WebSpeech fill:#431407,stroke:#f97316,color:#fed7aa
```

### Cloud Whisper Implementation

The `CloudWhisperEngine` constructs a multipart WAV file entirely in-memory (zero temp files) from raw 16-bit PCM:
1. Writes WAV header (44 bytes: RIFF, fmt, data chunks)
2. Appends PCM sample buffer
3. HTTP POST to Groq/OpenAI with `Content-Type: multipart/form-data`
4. Parses JSON response for transcription text

### Vosk Model Discovery

The `MultiAsrEngine` scans multiple paths for offline Vosk models:
- `./models/vosk-model-small-en-us-0.15/`
- `%APPDATA%/Dex/models/vosk-model-small-en-us-0.15/`
- Nested archive paths (handles double-wrapped zip extractions)

---

## 9. Deterministic Voice Router & Spoken Hotkeys

The `VoiceRouter` provides ultra-low-latency (<0.05ms) deterministic routing for common voice commands, bypassing the LLM entirely:

### Deterministic Actions

| Voice Command | Action | Latency |
|:---|:---|:---|
| `"open <app>"` / `"launch <app>"` | `OpenApp` — ShellExecuteW launch | <1ms |
| `"close <app>"` | `CloseApp` — Window termination | <1ms |
| `"focus <app>"` / `"switch to <app>"` | `FocusApp` — SetForegroundWindow | <1ms |
| `"system stats"` / `"how much ram"` | `GetSystemStats` — sysinfo query | <1ms |
| `"take a screenshot"` | `TakeScreenshot` — Screen capture | <1ms |
| `"show numbers"` | `ShowSomNumbers` — SOM overlay | <1ms |
| `"click <N>"` | `ClickSomNumber` — Targeted click | <1ms |
| `"snap window left/right/maximize"` | `SnapWindow` — Win32 SetWindowPos | <1ms |
| `"volume up/down/mute"` | `ControlHardware` — SendInput VK | <1ms |
| `"play/pause/next/previous"` | `ControlHardware` — Media keys | <1ms |
| `"scroll up/down"` | `ScrollMouse` — Win32 scroll event | <1ms |
| `"press ctrl+s"` / `"send alt+tab"` | `SendHotkey` — Keyboard injection | <1ms |
| `"deep research <topic>"` | `DeepResearch` — Web scraping + LLM | Async |
| `"run <skill name>"` | `ExecuteSkill` — Script execution | <20ms |
| `"create a skill to <desc>"` | `SelfEngineerSkill` — LLM → Script | Async |
| `"cancel"` / `"stop"` / `"never mind"` | `Cancel` — Abort current operation | <1ms |

### Routing Decision Logic

```mermaid
flowchart TB
    Input["Voice Transcript"]
    Input --> Clean["Strip politeness<br/><i>Hey Dex · Please · etc.</i>"]
    Clean --> Check1{"Compound sentence?<br/><i>Contains 'and', 'then', 'but'</i>"}
    Check1 -->|"Yes"| LLM["Route to LLM Planner<br/><i>Complex multi-step task</i>"]
    Check1 -->|"No"| Check2{"Conversational meta-question?<br/><i>'What is...' · 'Explain...'</i>"}
    Check2 -->|"Yes"| LLM
    Check2 -->|"No"| Check3{"Deterministic pattern?<br/><i>Regex match in ~50 patterns</i>"}
    Check3 -->|"Yes"| Deterministic["Deterministic Dispatch<br/><i><1ms · No LLM cost</i>"]
    Check3 -->|"No"| LLM

    style Deterministic fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style LLM fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
```

---

## 10. Perception & Actuation Engine

```mermaid
flowchart TB
    subgraph UIAutomation ["Windows UI Automation (UIA)"]
        UIA5["IUIAutomation5 COM<br/>Accessibility tree traversal"]
        UIATools["FindUiElementTool<br/>UiAutomationActuatorTool<br/>DumpWindowAccessibilityTreeTool"]
    end

    subgraph SetOfMark ["Set-of-Mark Visual Prompting"]
        SOMGen["Badge Generator<br/>Numbered overlay grid"]
        SOMClick["Click Dispatcher<br/>DPI-normalized coordinates"]
        SOMDPI["Multi-Monitor DPI<br/>Normalizer"]
    end

    subgraph VLMEngine ["Dual-Path VLM Perception"]
        VLMGround["VlmVisualGroundTool<br/>Element location by description"]
        VLMDescribe["VlmDescribeScreenTool<br/>Screen content analysis"]
    end

    subgraph BrowserBridge ["Chrome DOM Bridge"]
        ChromeNative["Chrome Native Messaging<br/>JSON protocol"]
        DOMInspect["BrowserDomInspectTool<br/>Accessibility tree"]
        DOMActuate["BrowserActuateTool<br/>Click · Type · Navigate"]
        BrowserTabs["BrowserTabsTool<br/>Tab management"]
    end

    subgraph TerminalMux ["ConPTY Terminal Multiplexer"]
        ConPTYCreate["TerminalSessionCreateTool"]
        ConPTYSend["TerminalSessionSendTool"]
        ConPTYRead["TerminalSessionReadTool"]
        ConPTYClose["TerminalSessionCloseTool"]
    end

    subgraph ComputerUse ["Computer Use Agent (CUA)"]
        CUA["ComputerTool<br/>Screenshot → Click/Type/Scroll<br/>Iterative visual grounding"]
    end

    style UIAutomation fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style SetOfMark fill:#431407,stroke:#f97316,color:#fed7aa
    style VLMEngine fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style BrowserBridge fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style TerminalMux fill:#4a044e,stroke:#d946ef,color:#f5d0fe
    style ComputerUse fill:#1e293b,stroke:#06b6d4,color:#a5f3fc
```

---

## 11. Native Tool System (49 Tools)

Every tool implements the `Tool` trait:

```rust
#[async_trait]
pub trait Tool: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn category(&self) -> ToolCategory;
    fn input_schema(&self) -> serde_json::Value;
    // Effect-based: the tool decides from its own arguments whether the
    // call needs a user decision (defaults to false).
    fn requires_approval(&self, _args: &serde_json::Value) -> bool { false }
    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError>;
}
```

### Complete Tool Catalog

| # | Tool Name | Category | Approval | Description |
|:---|:---|:---|:---|:---|
| 1 | `SystemStatsTool` | System | No | CPU, RAM, disk, uptime, temperatures |
| 2 | `ListWindowsTool` | System | No | Enumerate open windows with PIDs |
| 3 | `FocusWindowTool` | System | No | Bring window to foreground |
| 4 | `WaitForWindowTool` | Windows | No | Poll until a window/app appears (read-only) |
| 5 | `TypeTextTool` | System | **Yes** | Inject Unicode text via SendInput keystrokes |
| 6 | `ActiveContextTool` | System | No | Get foreground window + Git context |
| 7 | `ExecuteTerminalTool` | System | **Yes** | Run PowerShell/shell commands |
| 8 | `SnapWindowTool` | Windows | No | Position windows (left/right/maximize/minimize) |
| 9 | `ControlHardwareSettingTool` | Windows | **Yes** | Volume, media playback, brightness |
| 10 | `LaunchAppTool` | Windows | Only for shell/protocol targets | Universal app launcher (ShellExecuteW + Start Menu) |
| 11 | `SendHotkeyTool` | Windows | **Yes** | Inject keyboard shortcuts |
| 12 | `ScrollMouseTool` | Windows | No | Mouse wheel scroll events |
| 13 | `MultiAppOrchestratorTool` | Windows | **Yes** | Multi-app coordination sequences |
| 14 | `TerminalSessionCreateTool` | Terminal | **Yes** | Create ConPTY interactive session |
| 15 | `TerminalSessionSendTool` | Terminal | **Yes** | Send input to session |
| 16 | `TerminalSessionReadTool` | Terminal | **Yes** | Read session output |
| 17 | `TerminalSessionCloseTool` | Terminal | **Yes** | Close session |
| 18 | `ComputerUseTool` | Screen | Policy (actuation always asks) | Closed-loop CUA engine (observe/act/verify/recover) |
| 19 | `ComputerTool` | Screen | Only for observation actions | CUA-style screenshot + click/type/scroll |
| 20 | `TakeScreenshotTool` | Screen | No | Capture current screen |
| 21 | `TakeRegionScreenshotTool` | Screen | No | Capture one screen region (x/y/width/height, privacy-gated) |
| 22 | `WaitForScreenChangeTool` | Screen | No | Wait for the screen to settle/change instead of a fixed sleep (read-only) |
| 23 | `ShowSomNumbersTool` | Screen | No | Show numbered SOM overlay |
| 24 | `ClickSomNumberTool` | Screen | **Yes** | Click SOM badge by number |
| 25 | `FindUiElementTool` | UIA | No | Search UIA accessibility tree |
| 26 | `UiAutomationActuatorTool` | UIA | **Yes** | Interact with UIA elements |
| 27 | `DumpWindowAccessibilityTreeTool` | UIA | No | Full tree dump |
| 28 | `VlmVisualGroundTool` | VLM | No | Locate element by visual description |
| 29 | `VlmDescribeScreenTool` | VLM | No | Describe screen contents |
| 30 | `BrowserDomInspectTool` | Browser | No | Chrome DOM accessibility tree |
| 31 | `BrowserActuateTool` | Browser | Only for scroll | Click/type/navigate in Chrome |
| 32 | `BrowserTabsTool` | Browser | Only for `close` | Manage Chrome tabs |
| 33 | `ReadFileTool` | Files | Outside workspace | Read file contents |
| 34 | `WriteFileTool` | Files | **Yes** | Write/create files |
| 35 | `ListDirectoryTool` | Files | No | List directory contents |
| 36 | `SearchFilesTool` | Files | No | Search for files by pattern |
| 37 | `CodeEditTool` | Code | **Yes** | Exact string replacement in code |
| 38 | `ApplyPatchTool` | Code | **Yes** | Append/prepend code patches |
| 39 | `GitStatusTool` | Code | No | Git status + recent log |
| 40 | `CodingAgentTool` | Code | **Yes** | Agentic coding loop |
| 41 | `VoiceTextEditTool` | Voice | No | Select/delete/navigate text via voice |
| 42 | `WebSearchTool` | Web | No | Multi-engine web search |
| 43 | `FetchUrlTool` | Web | No | Fetch and extract web page content |
| 44 | `DeepResearchTool` | Web | **Yes** | Autonomous multi-page research synthesis |
| 45 | `RememberTool` | Memory | No | Store semantic memory |
| 46 | `RecallTool` | Memory | No | Retrieve memories by query |
| 47 | `ListMemoriesTool` | Memory | No | List all stored memories |
| 48 | `ExecuteSkillTool` | Skills | **Yes** | Run a registered skill script |
| 49 | `SelfEngineerSkillTool` | Skills | **Yes** | LLM generates + tests + persists a skill |

> **Note**: 49 tools are registered. Approval is decided per tool *and* by the effect-based autonomy policy: `type_text`, hotkeys, terminal exec, file writes, code edits/patches, SOM badge clicks, UIA actuation, browser click/type/navigate, skills and research always prompt, while Tier-3 classified actions (explicit-path launches, destructive clicks/tab closes, `close_app`) prompt at dispatch time regardless of which tool name carries them.

---

## 12. Self-Engineering Skills Engine

A breakthrough feature — Dex can autonomously write, test, debug, and persist its own executable scripts:

```mermaid
flowchart TB
    subgraph Trigger ["Trigger"]
        Voice["Voice: 'create a skill to...'"]
        Chat["Chat: 'make a script that...'"]
        Tool["Agent: SelfEngineerSkillTool"]
    end

    subgraph Engineer ["Self-Engineering Pipeline"]
        LLM["Heavy LLM<br/><i>Generate PowerShell script</i>"]
        Write["Write to scripts/ dir"]
        Test["Execute in sandbox<br/><i>20s timeout</i>"]
        Check{"Exit code 0?"}
        Repair["Auto-Debug<br/><i>Feed stderr to LLM</i><br/><i>repair_skill_script()</i>"]
        Save["Persist to manifest<br/><i>JSON catalog</i>"]
    end

    subgraph Runtime ["Future Execution"]
        Match["Phrase matching<br/><i>Skill triggers on voice/chat</i>"]
        Exec["Direct script execution<br/><i><20ms · Zero LLM cost</i>"]
    end

    Voice --> LLM
    Chat --> LLM
    Tool --> LLM
    LLM --> Write --> Test --> Check
    Check -->|"Yes"| Save
    Check -->|"No"| Repair --> Write
    Save --> Match --> Exec

    style Trigger fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style Engineer fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Runtime fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

### Built-in Preset Skills (8)

| Skill | Language | Trigger Phrases |
|:---|:---|:---|
| `lock_pc` | PowerShell | "lock my pc", "lock the computer" |
| `sleep_pc` | PowerShell | "sleep", "put to sleep" |
| `mute_volume` | PowerShell | "mute", "mute volume" |
| `volume_up` | PowerShell | "volume up", "louder" |
| `volume_down` | PowerShell | "volume down", "quieter" |
| `empty_recycle` | PowerShell | "empty recycle bin", "clear trash" |
| `media_play_pause` | PowerShell | "play", "pause", "play pause" |
| `screenshot_snipping` | PowerShell | "snip", "snipping tool" |

### Skill Definition Schema

```json
{
  "id": "uuid",
  "name": "lock_pc",
  "description": "Locks the PC screen",
  "language": "powershell",
  "triggers": ["lock my pc", "lock the computer"],
  "script_path": "scripts/lock_pc.ps1",
  "execution_count": 42,
  "last_executed_ms": 1725811200000,
  "created_at_ms": 1725724800000,
  "updated_at_ms": 1725724800000
}
```

---

## 13. Autonomous Web Research

The `DeepResearchTool` implements a fully autonomous multi-source web research pipeline:

```mermaid
flowchart TB
    Query["Research Query"]
    Query --> MultiSearch["Multi-Engine Search<br/><i>DuckDuckGo Structured → Lite → API → Bing</i>"]
    MultiSearch --> TopResults["Top N Search Results<br/><i>Title · URL · Snippet</i>"]
    TopResults --> ConcurrentFetch["Concurrent Page Scraping<br/><i>Parallel HTTP GET + HTML extraction</i>"]
    ConcurrentFetch --> ContentPool["Extracted Content Pool<br/><i>Clean text from multiple sources</i>"]
    ContentPool --> LLMSynthesis["LLM Synthesis<br/><i>Executive summary + full dossier</i>"]
    LLMSynthesis --> Artifact["Research Artifact<br/><i>Saved to ~/Documents/Dex/</i>"]
    LLMSynthesis --> Response["Response to User<br/><i>Summary + source citations</i>"]

    style MultiSearch fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style LLMSynthesis fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Artifact fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

### Multi-Engine Search Resilience

| Tier | Engine | Method | Notes |
|:---|:---|:---|:---|
| 1 | DuckDuckGo Structured | HTML POST scraping | Primary, most reliable |
| 2 | DuckDuckGo Lite | Lite HTML endpoint | Lighter fallback |
| 3 | DuckDuckGo API | JSON API | Instant answers only |
| 4 | Bing HTML | HTML scraping | Last resort fallback |

All web requests pass through `PrivacyGate::validate_egress` before executing.

---

## 14. Ambient Intelligence & Living Character

### Activity Bus Architecture

```mermaid
flowchart TB
    subgraph Sources ["Event Sources"]
        Exec["Execution Events<br/><i>Plan · Step · Tool · Completion</i>"]
        Voice["Voice Events<br/><i>Start · Transcribe · Stop</i>"]
        Agent["External Agent Logs<br/><i>Cursor · Claude Code</i>"]
        System["System Signals<br/><i>Window focus · Context change</i>"]
    end

    subgraph Pipeline ["Processing Pipeline"]
        Normalize["ActivityNormalizer<br/><i>Event → Milestone</i>"]
        Dedup["ActivityDeduplicator<br/><i>3000ms suppression window</i>"]
        Timeline["TimelineStore<br/><i>500-item bounded ring</i>"]
        Bus["ActivityBus<br/><i>Broadcast channel (256 cap)</i>"]
    end

    subgraph Consumers ["Reactive Consumers"]
        Attention["AttentionPolicy<br/><i>Normal · Focused · DND · Silent</i>"]
        Proactive["ProactiveEngine<br/><i>60s cooldown suggestions</i>"]
        PetMood["Pet Mood FSM<br/><i>6 moods · Auto-transition</i>"]
    end

    Exec --> Normalize
    Voice --> Normalize
    Agent --> Bus
    System --> Normalize
    Normalize --> Dedup --> Timeline
    Dedup --> Bus
    Bus --> Attention
    Bus --> Proactive
    Bus --> PetMood

    style Sources fill:#431407,stroke:#f97316,color:#fed7aa
    style Pipeline fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Consumers fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

### Null Wisp Mood State Machine

```mermaid
stateDiagram-v2
    [*] --> Idle: App startup

    Idle --> Listening: Voice session started
    Idle --> Thinking: Planning started
    Idle --> Working: Tool execution started
    Idle --> Speaking: TTS active

    Listening --> Thinking: Transcript routed to planner
    Listening --> Idle: Voice cancelled

    Thinking --> Working: Plan generated, executing steps
    Thinking --> ErrorMood: Planning failed

    Working --> Happy: All steps completed successfully
    Working --> ErrorMood: Step failed
    Working --> WaitingApproval: Dangerous tool detected

    Speaking --> Idle: TTS finished
    Speaking --> Listening: Barge-in detected

    WaitingApproval --> Working: User approved
    WaitingApproval --> Working: User rejected (step cancelled)

    Happy --> Idle: 5 second celebration timeout
    ErrorMood --> Idle: 10 second recovery timeout
```

| Mood | Visual Description | Trigger |
|:---|:---|:---|
| **Idle** | Gentle violet glow, slow sine-wave bobbing | No active task |
| **Listening** | Cyan pulsing glow, ear-tilt animation | Voice session active |
| **Thinking** | Rapid violet flicker, contracted body | LLM planning in progress |
| **Working** | Steady amber glow, expanded body | Tool execution in progress |
| **Happy** | Bright emerald burst, bounce animation | Execution completed |
| **ErrorMood** | Dim rose glow, shrink animation | Step or execution failed |
| **WaitingApproval** | Pulsing amber, side-to-side sway | Awaiting human approval |
| **Speaking** | Pulsing violet, mouth-like eye animation | TTS readout active |

---

## 15. Neural TTS & Voice Readout

Dex features a **zero-subscription neural TTS** system that enables the assistant to speak responses aloud:

```mermaid
flowchart LR
    subgraph Backend ["Rust Backend"]
        NativeTTS["NativeTtsEngine<br/><i>SAPI / Windows TTS</i>"]
    end

    subgraph Frontend ["React Frontend"]
        EdgeTTS["Edge Neural TTS<br/><i>WebSocket to Edge endpoint</i><br/><i>Studio-quality voices</i><br/><i>Zero subscription cost</i>"]
        WebTTS["Web Speech API<br/><i>window.speechSynthesis</i><br/><i>Fallback</i>"]
    end

    subgraph Integration ["Chat Integration"]
        Toggle["Voice Readout Toggle<br/><i>Speaker icon in chat header</i>"]
        AutoRead["Auto-Read<br/><i>Speaks assistant responses</i><br/><i>during voice assistant mode</i>"]
    end

    NativeTTS --> EdgeTTS
    EdgeTTS -->|"Fallback"| WebTTS
    Toggle --> AutoRead
    AutoRead --> EdgeTTS

    style Backend fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Frontend fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style Integration fill:#172554,stroke:#3b82f6,color:#bfdbfe
```

| TTS Engine | Quality | Cost | Availability |
|:---|:---|:---|:---|
| **Edge Neural TTS** | Studio (neural voices) | Free | Requires Edge WebSocket |
| **Web Speech API** | Moderate | Free | All modern browsers |
| **SAPI (Native Rust)** | Basic | Free | Windows built-in |

---

## 16. Frontend Architecture & Reactive Projections

### Event Demuxing (App.tsx)

```mermaid
sequenceDiagram
    participant Rust as Rust Backend
    participant IPC as Tauri IPC
    participant App as App.tsx Router
    participant ExecS as executionStore
    participant ChatS as chatStore
    participant GraphS as graphStore
    participant PetS as petStore
    participant VoiceS as voiceStore
    participant Widget as FloatingWidget
    participant TTS as ttsService

    Rust->>IPC: emit("execution:event", payload)
    IPC->>App: onEvent listener
    App->>ExecS: processEvent(event)
    App->>ChatS: processEvent(event)
    App->>GraphS: processEvent(event)
    App->>PetS: processEvent(event)

    Rust->>IPC: emit("voice:event", payload)
    IPC->>App: onEvent listener
    App->>VoiceS: processVoiceEvent(event)
    alt TranscriptionReady + Voice Readout ON
        App->>TTS: speak(assistant_response)
    end

    Rust->>IPC: emit("hotkey:trigger", key)
    IPC->>App: onEvent listener
    alt key == "dictation"
        App->>VoiceS: toggleDictation()
    else key == "assistant"
        App->>VoiceS: toggleAssistant()
    end

    Note over App: Window routing:<br/>?window=widget → FloatingWidget<br/>label=overlay → SomOverlay<br/>default → AppLayout
```

### Component & Store Architecture

```mermaid
graph TB
    subgraph Windows3 ["3 Tauri Windows"]
        WidgetWin["FloatingWidget<br/><i>Transparent companion</i>"]
        MainWin["AppLayout<br/><i>Full dashboard</i>"]
        OverlayWin["SomOverlay<br/><i>Fullscreen badges</i>"]
    end

    subgraph MainLayout ["Main Dashboard Layout"]
        Sidebar["Sidebar<br/><i>11 navigation tabs + pet card</i>"]
        MainContent["Main Content Area"]
    end

    subgraph FeatureViews ["17 Feature Views"]
        ChatView["ChatView<br/><i>Prompt + StepCards + Approval</i>"]
        GraphView["ExecutionGraph<br/><i>React Flow + Dagre DAG</i>"]
        PetView["PetCanvas<br/><i>HTML5 Canvas Null Wisp</i>"]
        TimelineView["ActivityTimeline<br/><i>Chronological events</i>"]
        SkillsView["SkillsView<br/><i>Script management</i>"]
        SettingsView["SettingsView<br/><i>Providers + Models + TTS</i>"]
        MemoryView["MemoryView<br/><i>Semantic K/V store</i>"]
        ModelsView["ModelManagementView<br/><i>ASR model lifecycle</i>"]
        AgentView["AgentMonitorView<br/><i>Cursor + Claude status</i>"]
        AttentionView["AttentionDiagnostics<br/><i>Mode selector</i>"]
        ContextView["ContextInspectorView<br/><i>Win32 + Git context</i>"]
        ProactiveView["ProactiveSuggestionsFeed<br/><i>Suggestion cards</i>"]
        OnboardingView["OnboardingWizard<br/><i>6-step setup</i>"]
        DictationHUD["DictationHUD<br/><i>Floating status pill</i>"]
        HistoryView["HistoryView<br/><i>Past runs + payloads</i>"]
        SomView["SomOverlay<br/><i>Numbered badge grid</i>"]
        FloatingView["FloatingWidget<br/><i>Desktop companion</i>"]
    end

    subgraph ZustandStores ["15 Zustand Stores"]
        ExecStore["executionStore<br/><i>Execution state + locking</i>"]
        ChatStore["chatStore<br/><i>Message history</i>"]
        GraphStore["graphStore<br/><i>React Flow nodes/edges</i>"]
        PetStore["petStore<br/><i>Mood + animations</i>"]
        VoiceStore["voiceStore<br/><i>Pipeline state + speaking</i>"]
        SkillsStore["skillsStore<br/><i>Skill CRUD + run state</i>"]
        TimelineStore2["timelineStore<br/><i>Activity feed</i>"]
        AttStore["attentionStore<br/><i>Mode + diagnostics</i>"]
        AgentStore["agentStore<br/><i>External agent sessions</i>"]
        CtxStore["contextStore<br/><i>Window + Git context</i>"]
        ModelStore["modelStore<br/><i>Model lifecycle</i>"]
        OnboardStore["onboardingStore<br/><i>Wizard state</i>"]
        PersStore["personalizationStore<br/><i>App casing profiles</i>"]
        PrivStore["privacyStore<br/><i>Capability flags</i>"]
        ProactStore["proactiveStore<br/><i>Suggestion feed</i>"]
    end

    Sidebar --> MainContent
    MainContent --> FeatureViews
    FeatureViews --> ZustandStores

    style Windows3 fill:#431407,stroke:#f97316,color:#fed7aa
    style ZustandStores fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style FeatureViews fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

### Dual-Mode IPC — Zero-Crash Architecture

`tauriBridge.ts` provides two modes:

| Mode | Environment | Behavior |
|:---|:---|:---|
| **Real IPC** | `npm run tauri dev` (desktop) | Calls real Tauri `invoke()` commands |
| **Mock IPC** | `npm run dev` (browser) | Returns comprehensive fake data for all 71 commands |

This means the entire frontend can be developed, tested, and iterated in a browser without compiling Rust.

---

## 17. IPC Layer — 95 Commands & 11 Event Streams

### Command Catalog (95 Commands across 14 Modules)

#### Execution Engine (9)
| Command | Signature |
|:---|:---|
| `start_execution` | `(goal: String) → Result<String, String>` |
| `start_execution_dry_run` | `(goal: String) → Result<String, String>` |
| `cancel_execution` | `(execution_id: String) → Result<(), String>` |
| `pause_execution` | `(execution_id: String) → Result<(), String>` |
| `resume_execution` | `(execution_id: String) → Result<(), String>` |
| `approve_step` | `(execution_id: String, step_id: String, approved: bool) → Result<(), String>` |
| `get_execution` | `(execution_id: String) → Result<Option<Execution>, String>` |
| `get_execution_history` | `(limit: Option<usize>) → Result<Vec<ExecutionSummary>, String>` |
| `get_payload` | `(execution_id: String, payload_key: String) → Result<Option<Value>, String>` |

#### Local Bridge Tokens (3)
| Command | Signature |
|:---|:---|
| `get_bridge_token_status` | `() → Result<BridgeTokenStatus, String>` |
| `generate_bridge_token` | `(scope: String) → Result<String, String>` |
| `revoke_bridge_token` | `(scope: String) → Result<(), String>` |

#### Semantic Memory (3)
| Command | Signature |
|:---|:---|
| `get_memories` | `() → Result<Vec<MemoryEntry>, String>` |
| `remember_memory` | `(key: String, value: String) → Result<(), String>` |
| `forget_memory` | `(key: String) → Result<(), String>` |

#### Settings & Provider Diagnostics (5)
| Command | Signature |
|:---|:---|
| `get_app_settings` | `() → Result<AppSettings, String>` |
| `save_app_settings` | `(settings: AppSettings) → Result<(), String>` |
| `test_llm_connection` | `(settings: Option<AppSettings>) → Result<String, String>` |
| `test_laya_connection` | `(endpoint: Option<String>) → Result<String, String>` |
| `evaluate_laya_decision` | `(transcript: String, endpoint: Option<String>) → Result<Value, String>` |

#### System Telemetry & Window Control (13)
| Command | Signature |
|:---|:---|
| `get_system_stats` | `() → SystemStats` |
| `list_desktop_windows` | `() → Vec<WindowInfo>` |
| `show_main_window` | `() → Result<(), String>` |
| `hide_main_window` | `() → Result<(), String>` |
| `toggle_main_window` | `() → Result<bool, String>` |
| `show_pet_window` | `() → Result<(), String>` |
| `hide_pet_window` | `() → Result<(), String>` |
| `toggle_pet_window` | `() → Result<bool, String>` |
| `get_pet_window_info` | `() → Result<PetWindowInfo, String>` |
| `save_pet_window_position` | `(x: i32, y: i32) → Result<(), String>` |
| `pet_drag_start` | `() → Result<(), String>` |
| `pet_drag_end` | `() → ()` |
| `pet_window_geometry` | `() → Result<PetGeometry, String>` |

#### Voice, Smart Dictation & Native TTS (16)
| Command | Signature |
|:---|:---|
| `start_dictation` | `(mode: String) → Result<String, String>` |
| `start_assistant` | `(mode: String) → Result<String, String>` |
| `start_continuous_listening` | `(session_type: Option<String>) → Result<String, String>` |
| `stop_continuous_listening` | `() → Result<Option<String>, String>` |
| `stop_dictation` | `() → Result<Option<String>, String>` |
| `cancel_dictation` | `() → Result<(), String>` |
| `get_voice_state` | `() → Result<VoiceState, String>` |
| `get_dictionary` | `() → Result<Vec<String>, String>` |
| `add_dictionary_term` | `(term: String) → Result<(), String>` |
| `remove_dictionary_term` | `(term: String) → Result<(), String>` |
| `get_language_profile` | `() → Result<LanguageProfile, String>` |
| `update_language_profile` | `(profile: LanguageProfile) → Result<(), String>` |
| `speak_native_tts` | `(text: String, voice: Option<String>, engine: Option<String>, rate: Option<f32>) → Result<(), String>` |
| `tts_status` | `() → Result<TtsStatus, String>` |
| `stop_native_tts` | `() → Result<(), String>` |
| `list_native_voices` | `() → Result<Vec<NativeVoiceInfo>, String>` |

#### Activity Timeline & Attention (4)
| Command | Signature |
|:---|:---|
| `get_timeline_snapshot` | `(limit: Option<usize>) → Result<Vec<ActivityItem>, String>` |
| `clear_timeline` | `() → Result<(), String>` |
| `get_attention_diagnostics` | `() → Result<DiagnosticSnapshot, String>` |
| `set_attention_mode` | `(mode: String) → Result<(), String>` |

#### External Coding Agents (2)
| Command | Signature |
|:---|:---|
| `get_agent_sessions` | `() → Result<Vec<AgentSession>, String>` |
| `detect_agent_installations` | `() → Result<Vec<AgentInstallation>, String>` |

#### Privacy & Data Portability (7)
| Command | Signature |
|:---|:---|
| `get_privacy_policy` | `() → Result<PrivacyPolicy, String>` |
| `update_privacy_policy` | `(policy: PrivacyPolicy) → Result<(), String>` |
| `check_signal_access` | `(signal: SignalType, purpose: PurposeTag, fields: Option<Vec<String>>) → Result<bool, String>` |
| `resolve_feature_flags` | `(flags: FeatureFlags) → Result<ResolvedCapabilities, String>` |
| `validate_egress_payload` | `(payload: String, destination: String) → Result<String, String>` |
| `export_user_data` | `(destination: Option<String>) → Result<String, String>` |
| `delete_user_data` | `(include_settings: bool) → Result<(), String>` |

#### Onboarding & Diagnostics (7)
| Command | Signature |
|:---|:---|
| `get_onboarding_status` | `() → Result<OnboardingStatus, String>` |
| `complete_onboarding` | `(default_provider: String) → Result<(), String>` |
| `get_environment_report` | `() → Result<EnvironmentReport, String>` |
| `reset_onboarding` | `() → Result<(), String>` |
| `run_preflight` | `() → Result<PreflightReport, String>` |
| `get_log_directory` | `() → String` |
| `open_log_directory` | `() → Result<(), String>` |

#### Context & Personalization (5)
| Command | Signature |
|:---|:---|
| `get_context_snapshot` | `(purpose: Option<PurposeTag>) → Result<ContextSnapshot, String>` |
| `invalidate_context` | `() → Result<(), String>` |
| `get_personalization_profile` | `() → Result<PersonalizationProfile, String>` |
| `update_personalization_profile` | `(profile: PersonalizationProfile) → Result<(), String>` |
| `set_app_style_mapping` | `(process_name: String, dev_case_mode: String) → Result<(), String>` |

#### Local Model Management (9)
| Command | Signature |
|:---|:---|
| `list_models` | `() → Result<Vec<ModelSpec>, String>` |
| `get_model_status` | `(model_id: String) → Result<ModelSpec, String>` |
| `set_active_model` | `(model_id: String) → Result<(), String>` |
| `warmup_model` | `(model_id: String) → Result<String, String>` |
| `download_model` | `(model_id: String) → Result<(), String>` |
| `cancel_model_download` | `(model_id: String) → Result<(), String>` |
| `fetch_available_models` | `(provider: String, api_key: String, base_url: String) → Result<Vec<ModelInfo>, String>` |
| `validate_provider` | `(provider: String, api_key: String, base_url: String) → ProviderValidationResult` |
| `test_model_connection` | `(provider: String, model: String, api_key: String, base_url: String) → Result<ModelTestResult, String>` |

#### Proactive Assistance & Pet Presence (6)
| Command | Signature |
|:---|:---|
| `get_proactive_suggestions` | `() → Result<Vec<ProactiveSuggestion>, String>` |
| `dismiss_suggestion` | `(suggestion_id: String) → Result<bool, String>` |
| `accept_suggestion` | `(suggestion_id: String) → Result<Option<String>, String>` |
| `get_pet_state` | `() → Result<PetPresenceState, String>` |
| `set_pet_mood` | `(mood: String) → Result<(), String>` |
| `set_pet_speech_bubble` | `(bubble: Option<String>) → Result<(), String>` |

#### Self-Engineering Skills (6)
| Command | Signature |
|:---|:---|
| `list_skills` | `() → Result<Vec<SkillDefinition>, String>` |
| `get_skill` | `(skill_id: String) → Result<Option<SkillDefinition>, String>` |
| `read_skill_code` | `(skill_id: String) → Result<String, String>` |
| `execute_skill` | `(skill_id: String, extra_args: Option<String>) → Result<SkillExecutionResult, String>` |
| `learn_new_skill` | `(name: String, description: String, triggers: Vec<String>, script_code: String) → Result<SkillDefinition, String>` |
| `self_engineer_skill` | `(intent: String, instruction: String) → Result<SkillDefinition, String>` |
### Event Streams (11)

| Event | Payload | Purpose |
|:---|:---|:---|
| `execution:event` | `ExecutionEvent` (18-variant discriminated union) | All execution state changes |
| `voice:event` | `VoiceEvent` (transcription, state changes) | Voice pipeline state |
| `overlay:badges` | `Vec<SomBadge>` | SOM overlay badge data for the badge grid |
| `overlay:highlight` | `HighlightTarget` | SOM overlay region highlight (screen grounding) |
| `overlay:point` | `PointTarget` | SOM overlay point marker (cursor grounding) |
| `activity:event` | `ActivityItem` | Timeline milestone |
| `attention:decision` | `AttentionDecision` | Attention policy evaluation |
| `pet:state` | `PetState` | Null Wisp mood updates |
| `proactive:suggestions` | `Vec<ProactiveSuggestion>` | Proactive suggestion feed |
| `hotkey:trigger` | `String` ("dictation" or "assistant") | Global hotkey pressed |
| `models:download_progress` | `DownloadProgress` | Model download percentage |

---

## 18. Storage Architecture

### SQLite Database (WAL Mode)

| Table | Schema | Purpose |
|:---|:---|:---|
| `kv_store` | `key TEXT PRIMARY KEY, value TEXT, updated_at INTEGER` | Settings, onboarding state, provider config |
| `execution_history` | `id TEXT PK, goal TEXT, status TEXT, created_at_ms INTEGER, duration_ms INTEGER, step_count INTEGER, has_error INTEGER, final_answer TEXT, steps_json TEXT, dry_run INTEGER` | Execution history (full step replay after restart; payloads stay memory-only) |
| `memories` | `id TEXT PK, key TEXT, value TEXT, metadata TEXT, created_at INTEGER` | Semantic memory store |

### Skills Manifest (JSON File)

Located at `%APPDATA%/Dex/skills/manifest.json` — persists all skill definitions with execution telemetry.

### Key-Value Conventions

| Key Pattern | Value Type | Purpose |
|:---|:---|:---|
| `llm.provider` | String | Active LLM provider name |
| `llm.api_key` | String | API key (encrypted at rest) |
| `llm.model` | String | Default model name |
| `llm.script_model` | String | Script engineering model |
| `privacy.*` | Boolean | Capability permission flags |
| `onboarding.completed` | `"true"` / `"false"` | First-run wizard status |
| `personalization.*` | JSON | Per-app casing profiles |

---

## 19. Security & Privacy Architecture

```mermaid
flowchart TB
    subgraph Inbound ["Inbound Signal Gating"]
        Audio["Audio Capture"]
        Screen["Screen Capture"]
        Windows["Window Titles"]
        Agents["Agent Observation"]
    end

    subgraph PrivacyGate ["PrivacyGate Engine"]
        Caps["Capability Flags<br/><i>Per-signal enable/disable</i>"]
        Redact["SecretRedactor<br/><i>Regex pattern scanner</i>"]
        Egress["DataEgressPolicy<br/><i>Cloud vs local-only mode</i>"]
    end

    subgraph Outbound ["Outbound Data"]
        LLMReq["LLM API Requests"]
        WebReq["Web Search Requests"]
        Skills["Skill Script Execution"]
    end

    Audio --> Caps
    Screen --> Caps
    Windows --> Caps
    Agents --> Caps
    Caps -->|"Allowed"| Redact
    Caps -->|"Blocked"| Drop["Signal Dropped"]
    Redact --> Egress
    Egress -->|"Cloud allowed"| LLMReq
    Egress -->|"Cloud allowed"| WebReq
    Egress -->|"Local only"| LocalBlock["Cloud requests blocked"]

    style PrivacyGate fill:#431407,stroke:#f97316,color:#fed7aa
    style Inbound fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style Outbound fill:#14532d,stroke:#22c55e,color:#bbf7d0
```

### SecretRedactor Patterns

| Pattern | Regex | Example Blocked |
|:---|:---|:---|
| Groq API Keys | `gsk_[A-Za-z0-9]{20,}` | `gsk_abc123...` |
| Grok/xAI Keys | `xai-[A-Za-z0-9]{20,}` | `xai-abc123...` |
| OpenRouter | `sk-or-v1-[A-Za-z0-9]{20,}` | `sk-or-v1-abc...` |
| Anthropic | `sk-ant-[A-Za-z0-9]{20,}` | `sk-ant-api03-...` |
| Google AI | `AIza[A-Za-z0-9_-]{35}` | `AIzaSy...` |
| GitHub PAT | `ghp_[A-Za-z0-9]{36}` | `ghp_abc...` |
| AWS Access Key | `AKIA[A-Z0-9]{16}` | `AKIAIOSFODNN...` |
| Slack Tokens | `xox[baprs]-[0-9A-Za-z-]+` | `xoxb-123...` |
| Private Keys | `-----BEGIN .* PRIVATE KEY-----` | PEM blocks |
| Bearer Tokens | `Bearer [A-Za-z0-9_.-]{20,}` | `Bearer eyJ...` |

### Pre-Commit Secret Scanner

`scripts/check-secrets.ps1` runs as a Git pre-commit hook scanning all staged files against the same patterns, blocking commits that contain credentials.

---

## 20. Concurrency Model & Threading

```mermaid
flowchart TB
    subgraph TokioRuntime ["Tokio Multi-Threaded Async Runtime"]
        T1["Task 1: Execution Event Bridge<br/><i>broadcast → Tauri emit</i>"]
        T2["Task 2: Activity Bus Bridge<br/><i>broadcast → activity:event</i>"]
        T3["Task 3: Agent Polling Ticker<br/><i>Every 3 seconds</i>"]
        T4["Task 4: VAD Silence Ticker<br/><i>Every 40ms</i>"]
        T5["Task 5: Voice Event Bridge<br/><i>voice_rx → voice:event</i>"]
    end

    subgraph SharedState ["Thread-Safe Shared State"]
        S1["Arc&lt;ExecutionRuntime&gt;"]
        S2["Arc&lt;Mutex&lt;VoicePipeline&gt;&gt;"]
        S3["Arc&lt;ActivityBus&gt;"]
        S4["Arc&lt;Mutex&lt;AgentMonitor&gt;&gt;"]
        S5["Arc&lt;PrivacyGate&gt;"]
        S6["Arc&lt;ContextEngine&gt;"]
        S7["Arc&lt;Mutex&lt;SkillManager&gt;&gt;"]
        S8["Arc&lt;ProactiveEngine&gt;"]
        S9["Arc&lt;AttentionPolicy&gt;"]
        S10["Arc&lt;ModelManager&gt;"]
    end

    subgraph LocalBridge ["Local REST Bridge Server"]
        REST["127.0.0.1:32123<br/><i>Local HTTP API for extensions</i>"]
    end

    subgraph TauriHandlers ["71 Tauri Command Handlers"]
        CMD["#[command] async fn<br/><i>Non-blocking · State extractor</i>"]
    end

    T1 --> S1
    T2 --> S3
    T3 --> S4
    T4 --> S2
    CMD --> S1
    CMD --> S2
    CMD --> S5
    CMD --> S6
    CMD --> S7
    REST --> S1

    style TokioRuntime fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style SharedState fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style TauriHandlers fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style LocalBridge fill:#431407,stroke:#f97316,color:#fed7aa
```

---

## 21. First-Run Onboarding Wizard

```mermaid
flowchart LR
    S1["Step 1<br/><b>Welcome</b><br/><i>Local-first privacy<br/>commitment</i>"]
    S2["Step 2<br/><b>Privacy Gate</b><br/><i>Audio capture ✓<br/>Window titles ✓<br/>Agent awareness ✓<br/>Screen capture ✓</i>"]
    S3["Step 3<br/><b>AI Provider</b><br/><i>6 providers + Grok<br/>Dual-model config<br/>Live health badges</i>"]
    S4["Step 4<br/><b>Hardware</b><br/><i>Microphone test<br/>ASR engine selection<br/>Offline verification</i>"]
    S5["Step 5<br/><b>Hotkeys</b><br/><i>F8 → Dictation<br/>F9 → Assistant<br/>Alt+V · Alt+A fallbacks</i>"]
    S6["Step 6<br/><b>Complete</b><br/><i>All 16 subsystems<br/>initialized ✅</i>"]

    S1 --> S2 --> S3 --> S4 --> S5 --> S6

    style S1 fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style S2 fill:#431407,stroke:#f59e0b,color:#fed7aa
    style S3 fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style S4 fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style S5 fill:#1e293b,stroke:#06b6d4,color:#a5f3fc
    style S6 fill:#14532d,stroke:#10b981,color:#bbf7d0
```

---

## 22. Design System — Obsidian Glassmorphism

### Color Palette

| Role | Color | Hex | Usage |
|:---|:---|:---|:---|
| Canvas Background | Deep Navy | `#0b0c10` | App-level background |
| Card Background | Dark Slate | `#11121c` — `#171827` | Panels, cards |
| Border Stroke | Subtle Gray | `#1e2030` — `#2b2d42` | Component borders |
| **Primary Accent** | Violet | `#8b5cf6` / `#7c3aed` | Agent actions, active states |
| **Voice Accent** | Cyan | `#06b6d4` / `#0891b2` | Dictation HUD, voice |
| **SOM Accent** | Amber | `#f59e0b` / `#d97706` | Set-of-Mark badges |
| **Success** | Emerald | `#10b981` / `#059669` | Completed steps |
| **Error** | Rose | `#f43f5e` / `#e11d48` | Failed steps |
| Primary Text | White 95% | `rgba(255,255,255,0.95)` | Headings, body |
| Secondary Text | White 60% | `rgba(255,255,255,0.60)` | Captions |

### Glassmorphism CSS

```css
backdrop-filter: blur(20px);
background: rgba(20, 20, 30, 0.85);
border: 1px solid rgba(255, 255, 255, 0.08);
```

### Typography

| Font | Weight | Usage |
|:---|:---|:---|
| **Inter** | 300–700 | All UI text |
| **Fira Code** | 400–600 | Code blocks, terminal, skill scripts |

---

## 23. Keyboard Shortcuts & Hotkeys

### Global Hotkeys (System-Wide, via Tauri Global Shortcut)

| Shortcut | Action |
|:---|:---|
| **F8** | Toggle Dictation |
| **F9** | Toggle Voice Assistant |
| **Alt + V** | Toggle Dictation (fallback) |
| **Alt + A** | Toggle Voice Assistant (fallback) |
| **Ctrl + Shift + A** | Toggle Voice Assistant (additional fallback) |
| **Escape** | Cancel active voice session |

### System Tray

| Action | Result |
|:---|:---|
| **Left-click tray icon** | Toggle floating widget visibility |
| **Right-click tray icon** | Show context menu |

---

## 24. Technology Stack

### Backend

| Technology | Version | Purpose |
|:---|:---|:---|
| **Rust** | 2021 Edition | Systems programming language |
| **Tauri** | v2 | Desktop framework (IPC + WebView2) |
| **Tokio** | Latest | Async runtime |
| **rusqlite** | Latest | SQLite WAL database |
| **windows-rs** | Latest | Win32, COM, UIA bindings |
| **cpal** | Latest | Cross-platform audio capture |
| **vosk** | Latest | Offline Kaldi ASR |
| **reqwest** | Latest | HTTP client (LLM APIs, web search) |
| **sysinfo** | Latest | System hardware monitoring |
| **enigo** | Latest | Input simulation (keyboard/mouse) |
| **arboard** | Latest | Clipboard access |
| **serde / serde_json** | Latest | Serialization framework |

### Frontend

| Technology | Version | Purpose |
|:---|:---|:---|
| **React** | 19 | UI framework |
| **TypeScript** | 5.7 | Type-safe JavaScript |
| **Vite** | 6 | Build tool + HMR |
| **Zustand** | 5 | State management (16 stores) |
| **Tailwind CSS** | v4 | Utility-first CSS |
| **@xyflow/react** | 12 | Execution graph visualization |
| **dagre** | 0.8 | DAG layout algorithm |
| **lucide-react** | Latest | Icon library |
| **clsx + tailwind-merge** | Latest | Class name utilities |

---

## 25. Project Structure

```
Dex/
├── 📄 package.json                 # Frontend dependencies & scripts
├── 📄 vite.config.ts               # Vite + Tailwind + path aliases
├── 📄 tsconfig.json                # TypeScript configuration
├── 📄 index.html                   # Entry HTML (Inter + Fira Code fonts)
├── 📄 README.md                    # This documentation
├── 📄 CHANGELOG.md                 # Version history
├── 📄 CONTRIBUTING.md              # Contribution guidelines
├── 📄 LICENSE                      # MIT License
├── 📄 .gitignore                   # Comprehensive ignore rules
│
├── 📁 src/                          # React Frontend (58 files)
│   ├── 📄 App.tsx                  # Window router + event demuxer
│   ├── 📄 main.tsx                 # React DOM mount
│   ├── 📁 layout/
│   │   ├── AppLayout.tsx           # Grid layout with sidebar + main
│   │   └── Sidebar.tsx             # 11-tab navigation with pet card
│   ├── 📁 features/                # 16 feature-organized views
│   │   ├── 📁 chat/               # Chat + StepCard + ApprovalModal
│   │   ├── 📁 graph/              # React Flow graph + inspector + nodes
│   │   ├── 📁 pet/                # HTML5 Canvas Null Wisp
│   │   ├── 📁 voice/              # Dictation HUD + waveform
│   │   ├── 📁 som/                # Set-of-Mark badge overlay
│   │   ├── 📁 timeline/           # Activity milestone timeline
│   │   ├── 📁 skills/             # ★ NEW — Script management UI
│   │   ├── 📁 widget/             # ★ NEW — Floating desktop companion
│   │   ├── 📁 attention/          # Attention diagnostics
│   │   ├── 📁 agents/             # External agent monitor
│   │   ├── 📁 context/            # Context inspector
│   │   ├── 📁 models/             # ASR model management
│   │   ├── 📁 memory/             # Semantic memory explorer
│   │   ├── 📁 onboarding/         # 6-step first-run wizard
│   │   ├── 📁 proactive/          # Proactive suggestion feed
│   │   └── 📁 settings/           # Full configuration panel
│   ├── 📁 stores/                  # 15 Zustand state stores
│   ├── 📁 services/
│   │   ├── tauri.ts               # Typed Tauri API wrapper
│   │   ├── tauriBridge.ts         # Mock IPC + event bridge
│   │   ├── ttsService.ts          # ★ NEW — Neural TTS (Edge + Web Speech)
│   │   └── webSpeechService.ts    # ★ NEW — Browser speech recognition
│   ├── 📁 types/                   # 13 TypeScript type definitions
│   ├── 📁 components/              # Shared (ErrorBoundary)
│   └── 📁 styles/                  # Global CSS + Tailwind v4
│
├── 📁 src-tauri/                    # Rust Native Backend
│   ├── 📄 Cargo.toml               # Rust deps + release profile
│   ├── 📄 tauri.conf.json          # 3-window config + bundle
│   ├── 📄 build.rs                 # Native library linking
│   ├── 📁 capabilities/            # Tauri permission capabilities
│   ├── 📁 src/                     # 133 Rust source files
│   │   ├── 📄 lib.rs              # App bootstrap + 5 background tasks + tray
│   │   ├── 📄 main.rs             # Entry point
│   │   ├── 📁 engine/             # ExecutionRuntime, Planner, AgentLoop, LLM, Router
│   │   ├── 📁 voice/              # Pipeline, VAD, AEC, WakeWord, ASR (Multi/Vosk/CloudWhisper)
│   │   ├── 📁 tools/              # 49 Tool implementations, Registry
│   │   ├── 📁 skills/             # ★ NEW — SkillManager, presets, self-engineering
│   │   ├── 📁 native/             # Win32, Web research, Overlay events, Local bridge
│   │   ├── 📁 commands/           # 95 IPC command handlers (16 modules)
│   │   ├── 📁 activity/           # Bus, Normalizer, Deduplicator, Timeline
│   │   ├── 📁 agents/             # Cursor + Claude monitoring
│   │   ├── 📁 attention/          # Policy, Diagnostics
│   │   ├── 📁 context/            # Win32 context engine
│   │   ├── 📁 privacy/            # PrivacyGate, SecretRedactor
│   │   ├── 📁 proactive/          # ProactiveEngine, PetMood
│   │   ├── 📁 storage/            # SQLite database
│   │   ├── 📁 state/              # AppSettings, ProviderConfig
│   │   ├── 📁 models/             # ASR model manager
│   │   ├── 📁 onboarding/         # OnboardingManager, diagnostics
│   │   ├── 📁 personalization/    # Per-app casing
│   │   └── 📁 terminal/           # ConPTY multiplexer
│   └── 📁 tests/                   # 24 integration test files · 304 tests total
│
├── 📁 models/                       # Local ASR models (gitignored)
├── 📁 scripts/                      # 7 build & codegen scripts
├── 📁 docs/                         # 20 specification documents
└── 📁 refrences/                    # Reference materials (gitignored)
```

---

## 26. Quickstart & Development

### Prerequisites

- **Windows 10 / 11** (64-bit)
- **Rust** 1.80+ (`rustup default stable`)
- **Node.js** 20+ or 22+
- **Microsoft C++ Build Tools** (MSVC toolchain)
- **WebView2** (pre-installed on Windows 10/11)

### Initial Setup

```powershell
git clone https://github.com/Neutron-0/Dex.git
cd Dex
npm install
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/setup-models.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/install-git-hooks.ps1
```

### Development Modes

```powershell
# Full desktop app with hot reload (Rust + React)
npm run tauri dev

# Frontend-only in browser (mock IPC, no Rust compilation)
npm run dev
```

---

## 27. Testing & Verification

### Running Tests

```powershell
cd src-tauri
cargo test --jobs 2     # All 304 tests (164 unit + 140 integration)
cargo check             # Zero compiler warnings
cd ..
npm run build           # TypeScript + Vite production build
scripts/check-secrets.ps1  # Zero credential leaks
```

### Test Suite Breakdown (304 Tests across 25 Suites)

| Test Suite | Tests | Coverage |
|:---|:---:|:---|
| `src-tauri/src/**` (lib unit tests) | 164 | Autonomy policy, workspace containment, SSRF guard, bridge token scopes, bridge HTTP framing/auth/deadlines, bounded directory listing & file search, sensitive-path policy, secret redaction (incl. Dex bridge tokens), payload bounds, plan gate, voice router, language profile persistence, personalization sanitization, provider credential isolation, bounded zip extraction, skill script safety, skill manifest atomicity, learned-skill purge, dictionary bounds, CDP failure handling, registry approval floor, custom-provider endpoint isolation, attention wire format, ConPTY caps |
| `activity_tests` | 5 | Activity normalization, dedup, bounded timeline, attention modes |
| `agent_tests` | 7 | Log tailer, Cursor/Claude adapters, resolver scoring, session tracking |
| `browser_bridge_tests` | 4 | Chrome native messaging, DOM lifecycle, tabs |
| `computer_use_e2e_tests` | 12 | Closed-loop CUA, autonomy tiers, focus binding, cancellation, dry-run |
| `conpty_terminal_tests` | 2 | ANSI stripping, session lifecycle |
| `context_tests` | 8 | TTL cache, privacy gating, personalization, context-aware casing |
| `developer_tools_tests` | 6 | Terminal exec, code edit, patch apply, git status |
| `e2e_integration_tests` | 4 | Voice→activity→proactive pipeline, context casing, privacy lockdown, model switching |
| `engine_tests` | 3 | Runtime execution, tool registry, approval-gated dispatch refusal |
| `laya_tests` | 5 | Laya intent/confidence routing |
| `model_tests` | 5 | Model catalog, status, download, activation, warmup, continuous listening |
| `pet_window_tests` | 2 | Pet topology clamp/reclamp after display changes |
| `privacy_tests` | 12 | PrivacyGate, secret redaction, egress policy, feature flags, onboarding |
| `proactive_tests` | 5 | Suggestion generation, cooldown, DND suppression, pet mood, dismissal |
| `security_and_regression_tests` | 9 | SSRF egress guards, token formats, regression locks |
| `skills_tests` | 5 | Preset init, phrase matching, custom learning, dual-model switching, Whisper enforcement |
| `smart_dictation_tests` | 11 | Filler removal, punctuation, casing, backtracking, dictionary, full pipeline |
| `storage_tests` | 3 | KV store, execution history, semantic memory |
| `uia_som_tests` | 2 | SOM badge generation, DPI normalization |
| `uia_som_tools_tests` | 4 | SOM lifecycle, UIA inspection, snap/hardware tools, voice text edit |
| `vlm_perception_tests` | 2 | VLM grounding lifecycle, VLM tools |
| `voice_assistant_tests` | 14 | Deterministic routing (open/close/stats/screenshot/SOM/media/scroll/hotkey), compound fallback, meta-questions, performance benchmark, model routing |
| `voice_tests` | 8 | VAD dB, resampler, silence detection, ASR benchmark, event serialization, pipeline state (1 live-device test is `#[ignore]`d for headless CI) |
| `wakeword_aec_tests` | 2 | AEC subtraction, wake word detection |

Result on the current tree: **303 passed, 0 failed, 1 ignored** (`cargo test`, Rust 1.97.1).

---

## 28. Build & Release

```powershell
# Production release build (.msi installer)
npm run tauri build

# Or use the build script
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-release.ps1
```

**Release Profile** (`Cargo.toml`):
```toml
[profile.release]
opt-level = 3
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

**Output**: `src-tauri/target/release/bundle/msi/Dex_0.3.0_x64_en-US.msi`

---

## 29. Roadmap — Dex v1.0

```mermaid
graph LR
    subgraph P1 ["Pillar 1<br/>Dev Tools"]
        D1["Terminal streaming sandbox<br/>AST refactoring (tree-sitter)<br/>Git manager (git2)"]
    end
    subgraph P2 ["Pillar 2<br/>Vision"]
        D2["DXGI Desktop Duplication<br/>Local VLM (MiniCPM-V)<br/>DirectX screen OCR"]
    end
    subgraph P3 ["Pillar 3<br/>OS Access"]
        D3["Full IUIAutomation5<br/>Semantic clipboard<br/>Window orchestration"]
    end
    subgraph P4 ["Pillar 4<br/>MCP & Agents"]
        D4["MCP JSON-RPC hub<br/>Sub-agent delegation<br/>IDE coordination"]
    end
    subgraph P5 ["Pillar 5<br/>Local SLM"]
        D5["llama-cpp-2 embedded<br/>Offline neural TTS<br/>Phoneme animation"]
    end
    subgraph P6 ["Pillar 6<br/>Companion"]
        D6["Transparent overlay<br/>Spatial companion<br/>Desktop-wide presence"]
    end

    P1 --> P2 --> P3 --> P4 --> P5 --> P6

    style P1 fill:#172554,stroke:#3b82f6,color:#bfdbfe
    style P2 fill:#14532d,stroke:#22c55e,color:#bbf7d0
    style P3 fill:#431407,stroke:#f97316,color:#fed7aa
    style P4 fill:#1a1b2e,stroke:#7c3aed,color:#c5c6c7
    style P5 fill:#1e293b,stroke:#06b6d4,color:#a5f3fc
    style P6 fill:#4a044e,stroke:#d946ef,color:#f5d0fe
```

---

## 30. Version History

| Version | Date | Highlights |
|:---|:---|:---|
| **v0.3.0** | Current | Self-engineering skills engine (8 presets + custom), floating desktop widget (3-window architecture), multi-tier ASR (Groq Whisper → OpenAI → Vosk), 6 LLM providers (+ Grok/xAI, Gemini, DeepSeek), dual-model routing, neural TTS (Edge + Web Speech), autonomous web research, spoken hotkeys (scroll, hotkey injection), 304 tests across 25 suites, system tray with widget toggle |
| **v0.2.0** | 2026-08-23 | Major architecture transformation: Tauri v2 + React 19 migration, ReAct execution engine, visual execution graph (React Flow + Dagre), unified Tool trait, typed IPC event bus, HTML5 Canvas Null Wisp |
| **v0.1.3** | 2026-08-11 | Published to GitHub (Neutron-0/Dex) |
| **v0.1.2** | 2026-08-11 | Null Wisp character with violet flame silhouette |
| **v0.1.0** | 2026-08-11 | Initial prototype — Rust/egui, SAPI TTS, Vosk STT |

See [CHANGELOG.md](CHANGELOG.md) for full details.

---

## 31. Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for full guidelines. Key architectural rules:

1. **Rust is the Execution Authority** — Never put execution, planning, or tool dispatch logic in React.
2. **One Engine, Multiple Projections** — Never fork separate execution logic for Chat, Graph, or Pet.
3. **The Graph is a Projection** — React Flow visualizes execution; it never drives state.
4. **Strong Typing for IPC** — Never use `any` for execution payloads; maintain strict Rust ↔ TypeScript parity.
5. **No UI Blocking** — All async operations run on Tokio tasks; never block Tauri command threads.

### Quality Gates

```powershell
cargo test          # All 304 tests must pass
cargo check         # Zero compiler warnings
npm run build       # Clean TypeScript + Vite build
scripts/check-secrets.ps1  # Zero credential leaks
```

---

## 32. Documentation Hub

| Document | Description |
|:---|:---|
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | System architecture, topology, execution state machine (rev 5.0) |
| [BACKEND.md](docs/BACKEND.md) | Rust backend, Tokio threading, SQLite schema, module layout |
| [FRONTEND.md](docs/FRONTEND.md) | React 19 architecture, Zustand stores, Dagre layout, UI hierarchy |
| [IPC.md](docs/IPC.md) | Full IPC catalog — 95 commands & 11 event streams |
| [TOOLS.md](docs/TOOLS.md) | 49-tool catalog, Tool trait, approval gating |
| [VOICE.md](docs/VOICE.md) | Audio pipeline, WASAPI, multi-tier ASR, smart formatting |
| [EXPANSION_PLAN.md](docs/EXPANSION_PLAN.md) | v1.0 roadmap — 6 pillars, phased delivery |
| [SECURITY.md](docs/SECURITY.md) | PrivacyGate, SecretRedactor, DataEgressPolicy |
| [ACTIVITY.md](docs/ACTIVITY.md) | Activity bus, 3000ms dedup, 500-item timeline |
| [STATUS.md](docs/STATUS.md) | 19 subsystems verified, 304 tests, 0 failures |
| [BASELINE.md](docs/BASELINE.md) | Performance benchmarks across operational phases |
| [AGENT_INTEGRATIONS.md](docs/AGENT_INTEGRATIONS.md) | Cursor & Claude Code non-invasive monitoring |
| [ATTENTION.md](docs/ATTENTION.md) | Attention policy state machine (4 modes) |
| [CONTEXT_ENGINE.md](docs/CONTEXT_ENGINE.md) | Win32 foreground detection, 5000ms TTL cache |
| [EXECUTION_GRAPH.md](docs/EXECUTION_GRAPH.md) | React Flow visual graph specification |
| [MIGRATION.md](docs/MIGRATION.md) | Egui 0.31 → Tauri v2 migration history |
| [MODELS_AND_HANDSFREE.md](docs/MODELS_AND_HANDSFREE.md) | Local model lifecycle & streaming download |
| [PRIVACY.md](docs/PRIVACY.md) | Capability permission decision matrix |
| [PROACTIVE_AND_PET.md](docs/PROACTIVE_AND_PET.md) | Null Wisp mood FSM & 60s cooldown suggestions |
| [SKILLS.md](docs/SKILLS.md) | Self-engineering skills system documentation |
| [CYBER_CAT.md](docs/CYBER_CAT.md) | Cyber Cat clips (all 19), triggers, edge/taskbar physics |
| [FEATURE_AUDIT.md](docs/FEATURE_AUDIT.md) | Independent feature-by-feature audit matrix with evidence |
| [VERIFICATION.md](docs/VERIFICATION.md) | How everything is verified: `npm run verify`, CDP smoke tour, manual checklist |
| [SCALABILITY.md](docs/SCALABILITY.md) | Measured footprint, scaling limits, low-end tuning, production checklist |
| [PRODUCTION.md](docs/PRODUCTION.md) | Release runbook: signing, installers, updates, rollback, logs, preflight, soak tests |

---

## 33. Research References & Acknowledgments

### Research Papers

| Paper | Relevance to Dex |
|:---|:---|
| [Set-of-Mark Visual Prompting for GPT-4V](https://arxiv.org/abs/2310.11441) | Foundations for the SOM numbered badge overlay — visual prompting with numbered markers for hands-free GUI interaction |
| [ReAct: Synergizing Reasoning and Acting in Language Models](https://arxiv.org/abs/2210.03629) | Core agent architecture — the ReAct loop of Reason → Act → Observe → Decide |

### Key Dependencies & Acknowledgments

| Project | Role in Dex |
|:---|:---|
| [Tauri](https://tauri.app/) | Desktop framework — Rust backend + WebView2 frontend |
| [Vosk](https://alphacephei.com/vosk/) | Local offline speech recognition (Alpha Cephei) |
| [React Flow / xyflow](https://reactflow.dev/) | Graph visualization for the execution DAG |
| [Dagre](https://github.com/dagrejs/dagre) | Directed graph layout algorithm |
| [windows-rs](https://github.com/microsoft/windows-rs) | Rust Win32 API bindings (Microsoft) |
| [Zustand](https://github.com/pmndrs/zustand) | Lightweight React state management |
| [Tailwind CSS](https://tailwindcss.com/) | Utility-first CSS framework |

---

## 34. License

Dex is licensed under the **MIT License**. See [LICENSE](LICENSE) for details.

---

<p align="center">
  <sub>Built with 🦀 Rust + ⚛️ React + 🔮 Ambient Intelligence</sub><br/>
  <sub>Dex v0.3.0 — 304 Tests · 19 Subsystems · 49 Tools · 95 IPC Commands · 11 Event Streams · 3 Windows · Zero Credential Leaks</sub>
</p>
