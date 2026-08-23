# DEX — Current Implementation Status & Roadmap

> **Specification**: Revision 3.8 (True Assistant Expansion)

---

## 1. What is Fully Working & Verified

* **Smart Dictation Pipeline (`src-tauri/src/voice/formatter.rs`, `commands.rs`, `dictionary.rs`) [Phase 3 Complete & Verified]**:
  - `DictationFormatter`: Vocal filler removal (`um`, `uh`, `er`), spoken punctuation conversion, sentence capitalization, and spacing normalization.
  - Word Collision Protection: Preserves words with punctuation roots (`periodically`, `questionable`, `pointing`, `colonel`, `summary`).
  - Developer Casing Modes: Deterministic transformations for `camelCase`, `snake_case`, `PascalCase`, and `kebab-case`.
  - `CommandParser`: Strict recognition of voice editing commands (`scratch that` backspacing, `undo that`, `clear all`, inline corrections) with conversation passthrough protection.
  - `PersonalDictionary`: Local-first custom domain vocabulary and multi-word phrase replacement with zero cloud egress.
  - Settings UI: React frontend controls for Smart Dictation formatting rules and Personal Dictionary management.
* **Voice Foundation Subsystem (`src-tauri/src/voice/`) [Phase 2 Complete & Verified]**:
  - `AudioCaptureHandle`: Resilient `cpal` 16kHz mono audio worker thread with native `StreamResampler`.
  - `VAD / SilenceDetector`: Energy-based RMS 30ms framing with silence trimming and toggle hangover.
  - `AsrEngine` Trait & Architecture: Pluggable STT contract with `VoskEngine`, `WhisperEngine` (`whisper-rs`), and `benchmark` suite.
  - `TextInjector`: High-speed `SendInput` Unicode typing and clipboard paste with prior clipboard backup & restoration.
  - `VoicePipeline`: Authoritative state machine supporting Push-to-Talk, Toggle, and clean Cancellation.
  - `DictationHUD` & `useVoiceStore`: React floating HUD with real-time waveform visualizer, mode badge, and status telemetry.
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
* **Chat Interface (`src/features/chat/`)**:
  - Live execution step accordions (`StepCard.tsx`).
  - Integrated Voice Dictation toggle & visual recording pulse.
  - Security & approval dialogs (`ApprovalModal.tsx`).
* **Living Pet Presence (`src/features/pet/`)**:
  - HTML5 Canvas vector renderer for the Null Wisp character.
  - State-driven expressions (`Idle`, `Thinking`, `Working`, `Happy`, `Error`).

---

## 2. Next Implementation Phases

* **Phase 4 (Voice Assistant — P0-C)**:
  - Fast deterministic voice command router ("open Chrome", "screenshot", "mute").
  - ReAct Execution Engine fallback for complex multi-step requests.
* **Phase 5 (Attention & Activity Timeline — P0-D)**:
  - `ActivityNormalizer`, `ActivityDeduplicator`, `ActivityBus`.
  - Explainable `AttentionPolicy`, notification cooldowns, and Timeline Drawer.
* **Phase 6 (External Agent Awareness — P0-E)**:
  - Non-invasive detection and log tailing for Cursor, Claude Code, Codex.
* **Phase 7 (Privacy, Onboarding & Security Hardening — P0-F)**.

---

## 3. Known Limitations & Operating Notes

* **Operating System**: Native Win32 window automation, GDI screen capture, and audio capture are designed for **Windows 10 / 11**.
* **Vosk Model**: The default offline model is loaded from `models/vosk-model-small-en-us-0.15/`.
