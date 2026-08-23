# DEX — Current Implementation Status & Roadmap

> **Specification**: Revision 3.8 (True Assistant Expansion)

---

## 1. What is Fully Working & Verified

* **Attention & Activity Timeline Subsystems (`src-tauri/src/activity/`, `src-tauri/src/attention/`) [Phase 5 Complete & Verified]**:
  - `ActivityNormalizer`: Pure, deterministic mapping converting execution events to human-readable milestone activities while suppressing intermediate progress noise.
  - `ActivityDeduplicator`: Sliding-window (3000ms) deduplication and occurrence count aggregation.
  - `TimelineStore`: Bounded in-memory circular buffer (500 items max) with snapshot recovery and non-fatal local persistence.
  - `AttentionPolicy`: Adaptive notification evaluation across 4 user modes (`Normal`, `Focused`, `Silent`, `DoNotDisturb`) with per-event cooldowns (5000ms).
  - Approval Security Override: Human approval requirement is enforced by the authoritative Execution Engine and cannot be bypassed by Silent/DND modes.
  - Frontend Projections: `ActivityTimeline` chronological view and `AttentionDiagnostics` developer screen with targeted Zustand subscriptions.
* **Voice Assistant Subsystem (`src-tauri/src/voice/router.rs`, `pipeline.rs`) [Phase 4 Complete & Verified]**:
  - `VoiceRouter`: High-performance deterministic pattern matcher (`< 0.05 ms`) routing speech to direct tools or falling back to the ReAct Execution Engine.
  - Safe Direct Tool Execution: Direct execution of `open <app>`, `close <app>`, `focus <app>`, `get_system_stats`, `take_screenshot`, `list_windows`, and `cancel` through `ToolRegistry` validation and permissions.
  - Conservative Fallback: Compound intents ("open X and tell me Y"), meta questions ("why did you close X?"), and complex commands safely route to the Execution Engine.
* **Smart Dictation Pipeline (`src-tauri/src/voice/formatter.rs`, `commands.rs`, `dictionary.rs`) [Phase 3 Complete & Verified]**:
  - `DictationFormatter`: Vocal filler removal (`um`, `uh`, `er`), spoken punctuation conversion, sentence capitalization, and spacing normalization.
  - Developer Casing Modes: Deterministic transformations for `camelCase`, `snake_case`, `PascalCase`, and `kebab-case`.
  - `CommandParser`: Strict recognition of voice editing commands (`scratch that` backspacing, `undo that`, `clear all`, inline corrections).
  - `PersonalDictionary`: Local-first custom domain vocabulary with zero cloud egress.
* **Voice Foundation Subsystem (`src-tauri/src/voice/`) [Phase 2 Complete & Verified]**:
  - `AudioCaptureHandle`: Resilient `cpal` 16kHz mono audio worker thread with native `StreamResampler`.
  - `VAD / SilenceDetector`: Energy-based RMS 30ms framing with silence trimming and toggle hangover.
  - `TextInjector`: High-speed `SendInput` Unicode typing and clipboard paste with prior clipboard backup & restoration.
* **Authoritative Rust Execution Engine (`src-tauri/src/engine/`)**:
  - State machine lifecycle, dynamic multi-step intent decomposition, plan versioning, and strong-typed discriminated event broadcast.
* **Native Tool System (`src-tauri/src/tools/`)**:
  - Full suite of Win32 automation tools, filesystem tools, search tools, and memory tools.

---

## 2. Next Implementation Phases

* **Phase 6 (External Agent Awareness — P0-E)**:
  - Non-invasive detection and log tailing for Cursor, Claude Code, Codex.
* **Phase 7 (Privacy, Onboarding & Security Hardening — P0-F)**.

---

## 3. Known Limitations & Operating Notes

* **Operating System**: Native Win32 window automation, GDI screen capture, and audio capture are designed for **Windows 10 / 11**.
* **Vosk Model**: The default offline model is loaded from `models/vosk-model-small-en-us-0.15/`.
