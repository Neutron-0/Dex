# DEX — Architecture Transformation & Migration History

## 1. Context & Legacy Architecture

The original prototype of Dex was implemented as a native Rust application using **eframe / egui 0.31** immediate-mode GUI:

```text
OLD ARCHITECTURE:
Rust
 └── eframe
      └── egui
           ├── Pet Window (Transparent)
           ├── Chat Viewport
           ├── Settings Viewport
           └── Custom Painter
```

### Challenges in the Legacy Prototype
1. **Lock Contention**: The immediate-mode UI render thread and background Tokio async runtime competed for a single monolithic `Arc<Mutex<UiShared>>`, causing UI stuttering and unresponsiveness during heavy network or tool operations.
2. **Fragmented Execution**: Local regex commands (`command.rs`), direct LLM token streaming (`ai.rs`), and multi-step plans (`planner.rs`) existed as separate, partially disconnected systems.
3. **Graph Limitations**: Visual execution flow was difficult to inspect, zoom, pan, and interact with in an immediate-mode canvas.

---

## 2. The Transformed Architecture

Dex was re-architected around a single, authoritative execution engine and modern web frontend:

```text
NEW ARCHITECTURE:
                    DEX
                     │
          ┌──────────┴──────────┐
          │                     │
     EXPERIENCE              ENGINE
          │                     │
 React 19 + TypeScript         Rust
          │                     │
 ┌────────┼─────────┐    ┌──────┼─────────────┐
 │        │         │    │      │             │
 Chat   Execution   Pet  Agent  Tools      Windows
        Graph       UI   Runtime
 │        │         │    │      │             │
 └────────┴─────────┴────┴──────┴─────────────┘
                    │
                Tauri 2 IPC
```

---

## 3. What Was Preserved vs. What Was Rebuilt

### Preserved (Native Subsystems)
* **Win32 Window & System Control**: Window enumeration, focus, minimize/restore, volume, synthetic inputs (`system.rs` $\rightarrow$ `src-tauri/src/native/win32.rs`).
* **Screen Capture**: GDI/DWM desktop capture to PNG (`screen.rs` $\rightarrow$ `src-tauri/src/native/screen_capture.rs`).
* **Filesystem & Web Tools**: Safe filesystem exploration and DuckDuckGo scraping.
* **Semantic Memory**: Key-value memory persistence.

### Rebuilt (Engine & Presentation)
* **Unified Execution Engine**: Replaces fragmented execution with a centralized, event-driven runtime in Rust (`src-tauri/src/engine/`).
* **Visual Execution Graph**: Built with `@xyflow/react` and Dagre deterministic layout.
* **Modern Chat Interface**: React 19 with autonomous step accordions and approval dialogs.
* **Living Pet Presence**: HTML5 Canvas vector animation of the Null Wisp character.
