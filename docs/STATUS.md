# DEX — Current Implementation Status & Roadmap

> **Specification**: Revision 3.8 (True Assistant Expansion)

---

## 1. What is Fully Working & Verified

* **External Agent Awareness (`src-tauri/src/agents/`) [Phase 6 Complete & Verified]**:
  - `CursorAdapter` & `ClaudeCodeAdapter`: Non-invasive process presence and incremental log tailing (`%APPDATA%/Cursor/logs`, `~/.claude/logs`) adhering to strict minimal data contracts.
  - `LogTailer`: Rotation- and truncation-resilient incremental log reader bounded to 64KB per poll.
  - `AgentStateResolver`: Pure deterministic confidence scorer (35% process-only, 75% active log, 85% waiting, 90% completion) with automatic evidence expiry.
  - Non-Polluting Architecture: External agents never enter the Dex Execution Engine or execution graph.
  - Milestone Transition Filtering: Suppresses polling noise and emits activities only on state changes.
  - `AgentMonitorView`: React dashboard showing detected installations, live observed sessions, confidence meters, and privacy guarantees.
* **Attention & Activity Timeline Subsystems (`src-tauri/src/activity/`, `src-tauri/src/attention/`) [Phase 5 Complete & Verified]**:
  - `ActivityNormalizer`, `ActivityDeduplicator`, `TimelineStore`, `AttentionPolicy`, and `AttentionDiagnostics`.
* **Voice Assistant Subsystem (`src-tauri/src/voice/router.rs`, `pipeline.rs`) [Phase 4 Complete & Verified]**:
  - `VoiceRouter`: High-performance deterministic pattern matcher (`< 0.05 ms`) routing speech to direct tools or falling back to the ReAct Execution Engine.
* **Smart Dictation Pipeline (`src-tauri/src/voice/formatter.rs`, `commands.rs`, `dictionary.rs`) [Phase 3 Complete & Verified]**:
  - `DictationFormatter`, `CommandParser` (backspacing), and `PersonalDictionary`.
* **Voice Foundation Subsystem (`src-tauri/src/voice/`) [Phase 2 Complete & Verified]**:
  - `AudioCaptureHandle`, `VAD`, `AsrEngine` (Vosk), `TextInjector`, and `DictationHUD`.
* **Authoritative Rust Execution Engine (`src-tauri/src/engine/`)**:
  - Dynamic multi-step intent decomposition, plan versioning, and strong-typed event broadcast.

---

## 2. Next Implementation Phases

* **Phase 7 (Privacy, Onboarding & Security Hardening — P0-F)**.

---

## 3. Known Limitations & Operating Notes

* **Operating System**: Native Win32 window automation, GDI screen capture, and audio capture are designed for **Windows 10 / 11**.
* **Vosk Model**: The default offline model is loaded from `models/vosk-model-small-en-us-0.15/`.
