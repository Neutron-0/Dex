# Dex System Expansion Plan: Towards Dex v1.0 & Beyond

> **Status**: Authoritative Expansion Blueprint  
> **Target Version**: Dex v1.0 Roadmap  
> **Current Baseline**: Dex v0.3.0 Release  

---

## 1. Executive Vision

Dex is designed as an **ambient, local-first intelligent assistant** operating under strict single-engine authority with non-intrusive ambient awareness.

While **v0.3.0** established the rock-solid foundation—durable SQLite persistence, offline Vosk/Whisper ASR, smart dictation with clipboard injection, zero-latency deterministic routing, and dynamic LLM reasoning—the **Dex v1.0 Expansion Roadmap** elevates Dex into an **omnipresent, vision-capable, autonomous operating system companion**.

```mermaid
mindmap
  root((Dex v1.0 Expansion))
    Pillar 1: Multimodal Vision & Perception
      DXGI 60fps Desktop Duplication
      MiniCPM-V 2.6 / Qwen2-VL Local SLMs
      Dynamic ROI & UI Element Detection
      Coordinate-Grounded Mouse/Key Actuation
    Pillar 2: Native OS Accessibility & UI Automation
      Windows IUIAutomation Tree Inspection
      Semantic Element Hierarchy
      Direct Pattern Actuation (No Blind Clicks)
      Live Form & Tree View Traversal
    Pillar 3: Model Context Protocol (MCP) Ecosystem
      Dex Native Tool Server Export
      Dynamic MCP Client Ingestion
      Decoupled Tool Protocol Integration
      Community Plugin Registry
    Pillar 4: Multi-Agent Collaboration Mesh
      Specialized Agent Roles (Planner, Coder, Critic)
      Bi-Directional External IDE Interventions
      Consensus & Verification Loops
      Sub-Agent Task Delegation
    Pillar 5: Zero-Cloud Embedded Intelligence
      In-Process llama-cpp-2 / wgpu Engine
      Hardware-Adaptive Quantized SLMs (3B)
      Zero-Cloud Offline Autonomy
      Speculative Decoding Pipeline
    Pillar 6: Floating Companion & Spatial UI
      Transparent Always-on-Top Overlay
      Offline Neural Voice Synthesis (Piper/Kokoro)
      Phoneme-Matched Vector Wisp Animation
      Ambient Contextual Productivity Coaching
```

---

## 2. Pillar 1: Multimodal Vision & Real-Time Screen Perception

### 2.1 Technical Architecture
Dex currently captures static screen buffers via GDI. The expansion transitions Dex to a real-time GPU-accelerated frame perception pipeline.

```mermaid
flowchart TD
    subgraph CapturePipeline ["DirectX GPU Frame Ingestion"]
        DWM["Desktop Windows Manager (DWM)"] --> DXGI["DirectX Desktop Duplication (DXGI)"]
        DXGI --> FrameBuffer["Shared GPU Frame Buffer (RGBA 60fps)"]
        FrameBuffer --> CropROI["Region of Interest (ROI) Cropper"]
        CropROI --> Downscale["Adaptive Downscaler & Tensor Encoder"]
    end

    subgraph VisionInference ["Vision Perception & Reasoning Engine"]
        Downscale --> VisionRouter{"Vision Inference Engine"}
        VisionRouter -->|Local Vision SLM| MiniCPM["MiniCPM-V 2.6 / Qwen2-VL (ONNX / Vulkan)"]
        VisionRouter -->|Cloud Multimodal| CloudVLM["Gemini 2.0 Flash / GPT-4o Multimodal"]
        MiniCPM --> Detections["Detected UI Elements & Visual Annotations"]
        CloudVLM --> Detections
    end

    subgraph SpatialAction ["Spatial Grounding & Actuation"]
        Detections --> Coords["Normalized Bounding Boxes [ymin, xmin, ymax, xmax]"]
        Coords --> ActionPlanner["Visual Action Planner"]
        ActionPlanner --> WinInput["Win32 SendInput (Click / Drag / Highlight)"]
    end
```

### 2.2 Key Capabilities & Deliverables
1. **DXGI Desktop Duplication API**: 60fps low-overhead frame grabbing in Rust using `windows::Win32::Graphics::Dxgi`.
2. **Local Vision SLM**: Quantized INT4 `MiniCPM-V 2.6` running via ONNX Runtime / Vulkan.
3. **Region of Interest (ROI) Tracking**: Dynamic crop bounding boxes around the active foreground window.
4. **Visual Tool Suite**:
   - `click_element_by_visual_description(query: &str)`
   - `inspect_screen_region(bbox: [f32; 4]) -> VisualAnalysis`
   - `watch_screen_for_visual_event(trigger: &str, timeout_ms: u64)`

---

## 3. Pillar 2: Native OS Accessibility & UI Automation

### 3.1 Technical Architecture
Rather than relying solely on pixel computer vision, Dex directly traverses the Windows **UI Automation (UIA)** semantic tree to identify buttons, menus, edit boxes, and lists.

```mermaid
sequenceDiagram
    autonumber
    actor User as User / ReAct Planner
    participant Agent as Dex Execution Engine
    participant UIA as Win32 UIAutomationCore (COM)
    participant TargetApp as Target Application (VS Code / Chrome / Word)

    User->>Agent: "Click the Run and Debug button in VS Code"
    Agent->>UIA: Query Element Tree for Process (Code.exe)
    UIA->>TargetApp: Enumerate Accessible Child Nodes
    TargetApp-->>UIA: Button Node: [Name: "Run and Debug", AutomationId: "workbench.view.debug"]
    UIA-->>Agent: ElementHandle with InvokePattern & Screen Rect
    alt Programmatic Invocation Available
        Agent->>UIA: ElementHandle.InvokePattern.Invoke()
        UIA->>TargetApp: WM_COMMAND Triggered (Instant 0ms)
    else Physical Click Fallback
        Agent->>TargetApp: Win32 SendInput (MouseClick at Node Center)
    end
    Agent-->>User: Step Completed (Target element activated reliably)
```

### 3.2 Key Capabilities & Deliverables
1. **Windows COM UIA Client (`src-tauri/src/native/uia.rs`)**: Full Rust bindings to `IUIAutomation5` with custom tree-walker filters.
2. **Semantic Actuation**: Invoke patterns directly (`InvokePattern`, `ValuePattern`, `SelectionItemPattern`) without synthetic cursor drift.
3. **Semantic Automation Tool Suite**:
   - `find_ui_element(app_name: &str, query: &str) -> ElementInfo`
   - `invoke_ui_element(element_id: &str) -> bool`
   - `set_ui_text_value(element_id: &str, text: &str) -> bool`
   - `dump_window_accessibility_tree() -> JsonTree`

---

## 4. Pillar 3: Model Context Protocol (MCP) Ecosystem

### 4.1 Technical Architecture
Dex acts as a dual-role **MCP Hub**: exporting all native OS tools to external agents while ingesting third-party MCP servers into its own planner.

```mermaid
flowchart LR
    subgraph ExternalClients ["External AI Clients"]
        ClaudeDesktop["Claude Desktop"]
        CursorIDE["Cursor IDE"]
        Windsurf["Windsurf"]
        GeminiCLI["Gemini CLI / Antigravity"]
    end

    subgraph DexCoreHub ["Dex Core (MCP Hub)"]
        MCPServer["Dex MCP Server (stdio / SSE)"]
        DexCore["Dex Execution Engine & Security Gate"]
        MCPClient["Dex MCP Client Manager"]
    end

    subgraph DexNativeTools ["Dex Native Windows Tools"]
        Win32Tools["Win32 System & Windows Tools"]
        ScreenTools["DXGI Vision & Screen Tools"]
        FileTools["Safe Filesystem Walker"]
        MemTools["SQLite Semantic Memory"]
    end

    subgraph ExternalMCPServers ["Third-Party MCP Servers"]
        GitHubMCP["GitHub MCP Server"]
        PostgresMCP["PostgreSQL MCP Server"]
        DockerMCP["Docker MCP Server"]
        BraveMCP["Brave Search MCP"]
    end

    ClaudeDesktop -->|JSON-RPC 2.0| MCPServer
    CursorIDE -->|JSON-RPC 2.0| MCPServer
    Windsurf -->|JSON-RPC 2.0| MCPServer
    GeminiCLI -->|JSON-RPC 2.0| MCPServer

    MCPServer <--> DexCore
    DexCore <--> Win32Tools
    DexCore <--> ScreenTools
    DexCore <--> FileTools
    DexCore <--> MemTools

    DexCore <--> MCPClient
    MCPClient -->|Connect| GitHubMCP
    MCPClient -->|Connect| PostgresMCP
    MCPClient -->|Connect| DockerMCP
    MCPClient -->|Connect| BraveMCP
```

---

## 5. Pillar 4: Multi-Agent Collaboration Mesh & IDE Bridge

### 5.1 Technical Architecture
Upgrade from a single ReAct loop to an orchestrated mesh of specialized sub-agents with bi-directional integration into developer IDEs.

```mermaid
stateDiagram-v2
    [*] --> Idle

    state "Master Orchestration" as Orchestration {
        GoalReceived --> MasterPlanner
        MasterPlanner --> TaskDecomposition
        TaskDecomposition --> RoleDelegation
    }

    state "Parallel Sub-Agent Execution Mesh" as SubAgents {
        state "Research Sub-Agent (Web / Files)" as ResAgent
        state "Coder Sub-Agent (Edits / Tests)" as CodeAgent
        state "Verification Sub-Agent (Linter / Critic)" as VerAgent
    }

    state "External IDE Bi-Directional Bridge" as IDEBridge {
        state "Cursor / Claude Code Log Tailer" as LogTail
        state "Prompt Injector & Feedback Loop" as PromptInj
    }

    Idle --> Orchestration : User Goal / Proactive Trigger
    RoleDelegation --> ResAgent : Deep Research
    RoleDelegation --> CodeAgent : Multi-File Code Changes
    RoleDelegation --> IDEBridge : Coordinate External IDE

    ResAgent --> VerAgent : Evidence
    CodeAgent --> VerAgent : Code Changes
    IDEBridge --> VerAgent : IDE Status

    VerAgent --> ConsensusCheck
    ConsensusCheck --> Replanning : Discrepancy Found
    Replanning --> MasterPlanner
    ConsensusCheck --> Synthesis : Verification Passed
    Synthesis --> [*]
```

---

## 6. Pillar 5: Zero-Cloud Embedded Intelligence (SLM Engine)

### 6.1 Technical Architecture
Embed local LLM execution directly into the Rust process using `llama-cpp-2` / `wgpu` for zero-network execution.

```mermaid
graph TD
    Prompt["User Request / Ambient Trigger"] --> Gate{"Hardware & Security Policy"}

    Gate -->|Offline / High Security| LocalSLM["Embedded Rust SLM Runtime (llama-cpp-2 / wgpu)"]
    Gate -->|Cloud Allowed & Complex| CloudLLM["Cloud Provider (Claude 3.5 / GPT-4o / Gemini)"]

    subgraph LocalTiers ["Local-First Model Tiering"]
        LocalSLM --> Tier1["Tier 1: 0-20ms (Regex & Grammar Fast Path)"]
        LocalSLM --> Tier2["Tier 2: 50-150ms (Llama 3.2 1B / 3B Q4_K_M)"]
        LocalSLM --> Tier3["Tier 3: 200-500ms (Qwen 2.5 7B Q4_K_M)"]
    end

    Tier1 --> Exec["Step Generation & Tool Execution"]
    Tier2 --> Exec
    Tier3 --> Exec
    CloudLLM --> Exec
```

---

## 7. Pillar 6: Floating Companion & Spatial UI (Living Desktop Presence)

### 7.1 Technical Architecture
Grant the **Null Wisp** companion a physical desktop presence as a borderless, transparent, always-on-top window with local neural TTS.

```mermaid
flowchart TD
    subgraph WindowManagement ["Spatial Multi-Window Architecture"]
        Tray["System Tray"] --> WindowMgr["Tauri Window Manager"]
        WindowMgr --> MainWindow["Main Window (Chat, Graph, Tools)"]
        WindowMgr --> PetWindow["Transparent Overlay Pet Window (Always-on-Top)"]
    end

    subgraph NeuralTTS ["Offline Neural TTS & Lip-Sync"]
        SpeechText["Agent Speech / Thought"] --> PiperTTS["Offline Neural TTS Engine (Piper / Kokoro)"]
        PiperTTS --> AudioOut["WASAPI Audio Output"]
        PiperTTS --> Phonemes["Phoneme & Amplitude Stream"]
        Phonemes --> VectorMorph["Null Wisp Canvas (Phoneme-Matched Vector Morphing)"]
        VectorMorph --> PetWindow
    end

    subgraph ProactiveCoaching ["Contextual Ambient Coaching"]
        ActivityBus["Activity Bus Events"] --> Rules["Contextual Coaching Engine"]
        Rules -->|Build Failed| Notify1["Speech Bubble: 'Build failed on line 102'"]
        Rules -->|Focus Milestone| Notify2["Speech Bubble: '90m focus achieved. Take a 5m stretch!'"]
        Notify1 --> PetWindow
        Notify2 --> PetWindow
    end
```

---

## 8. Implementation Schedule & Milestones

```mermaid
gantt
    title Dex Technical Expansion Roadmap (v0.3.0 to v1.0)
    dateFormat  YYYY-MM-DD
    section Pillar 1: Vision & Perception
    DXGI Desktop Duplication Engine       :p1_1, 2026-09-01, 14d
    MiniCPM-V 2.6 / ONNX Integration     :p1_2, after p1_1, 18d
    Visual Coordinate Action Grounding    :p1_3, after p1_2, 14d

    section Pillar 2: OS Accessibility
    Windows COM UIA Layer Integration     :p2_1, 2026-09-15, 14d
    Semantic Element Tree Querying        :p2_2, after p2_1, 12d
    Direct Pattern Actuation Tools        :p2_3, after p2_2, 10d

    section Pillar 3: MCP Ecosystem
    Dex Native MCP Server Export          :p3_1, 2026-10-01, 14d
    Dynamic External MCP Client           :p3_2, after p3_1, 14d
    MCP Security Sandbox & Permissions    :p3_3, after p3_2, 10d

    section Pillar 4: Multi-Agent Mesh
    Specialized Sub-Agents (Coder/Critic) :p4_1, 2026-10-20, 16d
    Bi-Directional IDE Interventions      :p4_2, after p4_1, 14d

    section Pillar 5: Embedded Intelligence
    In-Process llama-cpp-2 Engine         :p5_1, 2026-11-05, 18d
    Hardware-Adaptive Quantized SLMs      :p5_2, after p5_1, 14d

    section Pillar 6: Spatial Companion
    Transparent Overlay Pet Window        :p6_1, 2026-11-20, 12d
    Offline Neural TTS & Lip-Sync         :p6_2, after p6_1, 16d
```
