# Dex — Ambient AI Desktop Agent

> **A native Windows ambient AI agent whose character is the interface, whose execution engine is the core system, and whose visual execution graph exposes what the agent is doing, why it is doing it, and what happens next.**

---

## Overview

**Dex** is an autonomous desktop companion and system automation assistant for Windows. Dex combines:
* **A Living Desktop Companion**: An animated vector-rendered persona (**Null Wisp**) that reacts dynamically to system and agent execution states.
* **An Authoritative Execution Engine**: A deterministic, multi-step ReAct planning and execution runtime written in Rust that decomposes user intents into safe, observable operations.
* **A Visual Execution Graph**: An interactive React Flow canvas that renders real-time execution topologies, showing step dependencies, live tool statuses, and structured observations.
* **Unified Interface Projections**: Chat, visual execution graph, voice interactions, and character emotions all subscribe to one single authoritative execution event stream over Tauri 2 IPC.

```text
                                  USER
                                   │
                    ┌──────────────┼──────────────┐
                    ▼              ▼              ▼
                  CHAT           VOICE         HOTKEY
                    │              │              │
                    └──────────────┼──────────────┘
                                   ▼
                       ┌───────────────────────┐
                       │ RUST EXECUTION RUNTIME│
                       │    (Authoritative)    │
                       └───────────┬───────────┘
                                   │
              ┌────────────────────┼────────────────────┐
              ▼                    ▼                    ▼
           PLANNER              EXECUTOR              TOOLS
      (Plan v1, v2...)       (Step Dispatch)    (System, Screen...)
              │                    │                    │
              └────────────────────┼────────────────────┘
                                   ▼
                       ┌───────────────────────┐
                       │   EXECUTION HISTORY   │
                       │ (Durable / Versioned) │
                       └───────────┬───────────┘
                                   │
                 ┌─────────────────┴─────────────────┐
                 ▼                                   ▼
         STRUCTURED EVENTS                   STREAMING DELTAS
        (`execution:event`)                 (`execution:stream`)
                 │                                   │
                 └─────────────────┬─────────────────┘
                                   ▼
                              TAURI 2 IPC
                                   │
                 ┌─────────────────┴─────────────────┐
                 │          ZUSTAND PROJECTIONS      │
                 ├─────────────────┬─────────────────┤
                 ▼                 ▼                 ▼
             CHAT VIEW        GRAPH VIEW          PET VIEW
         (Human Summary)  (React Flow Canvas)  (Wisp Vector)
```

---

## What Dex Does

1. **Autonomous Multi-Step Planning**: Understands complex user goals, formulates step-by-step plans with explicit dependencies, and dynamically replans upon encountering errors or missing data.
2. **Native Windows Automation**: Enumerate, focus, minimize, and restore application windows; inspect CPU, memory, and battery status; simulate keyboard typing and mouse input.
3. **Screen Vision**: High-performance GDI/DWM desktop screen capture for visual inspection and multimodal understanding.
4. **Local Filesystem Exploration**: Safe recursive file search, directory tree inspection, and protected file reading/writing.
5. **Real-time Web Search**: DuckDuckGo search integration and web page text extraction.
6. **Persistent Semantic Memory**: Key-value memory store persisted across sessions.
7. **Human-in-the-Loop Security**: Sensitive operations (e.g. file writing, typing automation) trigger interactive approval dialogs before execution.

---

## Core Technology Stack

* **Desktop Framework**: [Tauri 2.0](https://tauri.app/) (Rust + WebView2)
* **Frontend UI**: [React 19](https://react.dev/), [TypeScript 5.7](https://www.typescriptlang.org/), [Vite 6](https://vitejs.dev/)
* **State Management**: [Zustand 5](https://github.com/pmndrs/zustand)
* **Visual Execution Graph**: [@xyflow/react](https://reactflow.dev/) (React Flow) with [Dagre](https://github.com/dagrejs/dagre) layout engine
* **Styling**: [Tailwind CSS v4](https://tailwindcss.com/) (Obsidian glassmorphism theme)
* **Native Execution Backend**: Rust 1.80+ with `windows-rs`, `tokio`, `sysinfo`, `image`, `cpal`, `vosk`, `reqwest`

---

## Project Structure

```text
Dex/
├── package.json                     # Frontend dependencies & scripts
├── vite.config.ts                   # Vite configuration
├── tsconfig.json                    # TypeScript compiler configuration
├── index.html                       # Base HTML entrypoint
│
├── src/                             # React 19 Frontend
│   ├── types/
│   │   ├── execution.ts             # Strongly typed domain models & event union
│   │   └── settings.ts              # Settings & telemetry interfaces
│   ├── services/
│   │   └── tauri.ts                 # Typed Tauri IPC bridge
│   ├── stores/
│   │   ├── executionStore.ts        # Authoritative Execution cache
│   │   ├── chatStore.ts             # Chat transcript & approval modals
│   │   ├── graphStore.ts            # Graph topology, layout & node selection
│   │   └── petStore.ts              # Pet mood & animation state
│   ├── features/
│   │   ├── chat/                    # Chat container, step cards, approval modal
│   │   ├── graph/                   # React Flow canvas, custom nodes, inspector
│   │   ├── pet/                     # Null Wisp HTML5 Canvas vector renderer
│   │   ├── memory/                  # Semantic memory explorer
│   │   └── settings/                # Provider and model settings
│   ├── layout/                      # Split view layout & navigation sidebar
│   ├── styles/                      # Tailwind CSS & custom styling
│   ├── App.tsx                      # Root component & central event demux
│   └── main.tsx                     # Frontend entrypoint
│
├── src-tauri/                       # Native Rust Execution Backend
│   ├── Cargo.toml                   # Rust dependencies
│   ├── tauri.conf.json              # Tauri application configuration
│   ├── src/
│   │   ├── main.rs                  # Native application entrypoint
│   │   ├── lib.rs                   # Tauri setup, background event bridge
│   │   ├── engine/                  # Core execution runtime, planner, executor, events
│   │   ├── tools/                   # Unified Tool trait & native ToolRegistry
│   │   ├── native/                  # Win32, screen capture, files, web, memory
│   │   ├── commands/                # Tauri IPC command handlers
│   │   └── state/                   # AppSettings & persistence
│   └── tests/
│       └── engine_tests.rs          # End-to-end integration tests
│
└── docs/                            # Comprehensive Technical Documentation
    ├── ARCHITECTURE.md              # Deep-dive architecture design
    ├── EXECUTION_GRAPH.md           # Graph semantics, layout, and inspector
    ├── IPC.md                       # IPC commands & event schemas
    ├── TOOLS.md                     # Tool registry & creating new tools
    ├── FRONTEND.md                  # Frontend structure & state projections
    ├── BACKEND.md                   # Rust engine & subsystem internals
    ├── MIGRATION.md                 # Migration from egui prototype
    ├── STATUS.md                    # Implementation status & roadmap
    └── SECURITY.md                  # Security policies & approval gates
```

---

## Getting Started

### Prerequisites
* **Windows 10 / 11** (64-bit)
* **Rust**: `1.80+` (Install via [rustup.rs](https://rustup.rs/))
* **Node.js**: `v20+` or `v22+` (Install via [nodejs.org](https://nodejs.org/))
* **Build Tools**: Microsoft C++ Build Tools (MSVC) / Visual Studio with C++ Desktop Development

### Installation & Run

1. **Clone the repository:**
   ```bash
   git clone https://github.com/Neutron-0/Dex.git
   cd Dex
   ```

2. **Install frontend dependencies:**
   ```bash
   npm install
   ```

3. **Run in Tauri Desktop Development Mode:**
   ```bash
   npm run tauri dev
   # or: cargo tauri dev
   ```

4. **Build Production Release:**
   ```bash
   npm run build
   npm run tauri build
   ```

---

## Running Tests

### Rust Unit & Integration Tests
```bash
cd src-tauri
cargo test --test engine_tests
```

### Frontend Typecheck & Build
```bash
npm run build
```

---

## Documentation Index

For in-depth guides and developer documentation, see:

* [Architecture Deep Dive](docs/ARCHITECTURE.md)
* [Visual Execution Graph Guide](docs/EXECUTION_GRAPH.md)
* [IPC & Event Schema Reference](docs/IPC.md)
* [Tool System & Adding Tools](docs/TOOLS.md)
* [Frontend Projections Guide](docs/FRONTEND.md)
* [Backend Engine Internals](docs/BACKEND.md)
* [Migration History](docs/MIGRATION.md)
* [Current Status & Limitations](docs/STATUS.md)
* [Contributing Guidelines](CONTRIBUTING.md)
* [Security Policy](docs/SECURITY.md)

---

## License

This project is licensed under the [MIT License](LICENSE).
