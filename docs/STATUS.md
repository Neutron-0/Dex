# DEX — Current Implementation Status & Roadmap

## 1. What is Fully Working & Verified

* **Authoritative Rust Execution Engine (`src-tauri/src/engine/`)**:
  - State machine lifecycle (`Received`, `Planning`, `Executing`, `Observing`, `Deciding`, `Completed`, `Failed`, `Replanning`).
  - Dynamic multi-step intent decomposition.
  - Plan versioning ($v_1 \rightarrow v_2$) on observation failure.
  - Strong-typed discriminated `ExecutionEvent` broadcast stream over Tauri IPC.
* **Native Tool System (`src-tauri/src/tools/`)**:
  - `get_system_stats`: Win32 CPU, RAM, battery telemetry.
  - `list_windows`, `focus_window`, `type_text`: Win32 window management & synthetic typing.
  - `take_screenshot`: High-performance GDI screen capture.
  - `read_file`, `write_file`, `list_directory`, `search_files`: Safe filesystem operations.
  - `web_search`, `fetch_url`: DuckDuckGo query & URL content extraction.
  - `remember`, `recall`, `list_memories`: Semantic long-term memory store.
* **React Flow Visual Execution Graph (`src/features/graph/`)**:
  - Interactive canvas with zoom, pan, and minimap.
  - Deterministic Dagre DAG layout (Top-to-Bottom, collision-free).
  - Custom `ExecutionNode` with status badges, tool icons, and duration chips.
  - Step Inspector Drawer displaying raw thoughts, tool arguments, and observations.
* **Chat Interface (`src/features/chat/`)**:
  - Live execution step accordions (`StepCard.tsx`).
  - Quick action chips for instant system queries.
  - Security & approval dialogs (`ApprovalModal.tsx`).
* **Living Pet Presence (`src/features/pet/`)**:
  - HTML5 Canvas vector renderer for the Null Wisp character.
  - State-driven expressions (`Idle`, `Thinking`, `Working`, `Happy`, `Error`).
* **Split View Master Layout (`src/layout/AppLayout.tsx`)**:
  - Side-by-side Chat and Graph workspaces with active execution status bar.

---

## 2. What is Partially Implemented / Next Steps

* **Offline Voice Recognition (Vosk)**:
  - Vosk CPAL audio capture exists in native reference; dedicated Tauri IPC streaming toggle can be wired to global hotkeys.
* **Multi-Monitor Screen Capture**:
  - Screen capture currently captures primary display metrics; multi-monitor selection can be added.
* **Cloud LLM Streaming Expansion**:
  - Multi-provider settings exist; streaming token SSE bridge can be expanded for custom remote endpoints.

---

## 3. Known Limitations

* **Operating System**: Native Win32 window automation, GDI screen capture, and SAPI TTS are designed exclusively for **Windows 10 / 11**.
* **Large Payloads**: Screenshot Base64 payloads are stored in memory and referenced by ID to prevent IPC event saturation.
