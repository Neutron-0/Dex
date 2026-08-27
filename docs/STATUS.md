# DEX — Current Implementation Status & Roadmap

> **Specification**: Revision 3.8 (True Assistant Expansion)

---

## 1. What is Fully Working & Verified

* **Hands-Free & Model Management (`src-tauri/src/models/`, `src-tauri/src/voice/`) [Phase 9 Complete & Verified]**:
  - `ModelCatalog`: Authoritative registry of standard local models (Vosk Small/Large, Whisper GGML Base/Small, MiniCPM-V 2.6).
  - `ModelManager`: Local filesystem inspection, async download progress tracking (`models:download_progress`), cancellation handles, warmup readiness validation, and active engine switcher.
  - `DictationMode::Continuous`: Hands-free continuous voice interaction with non-teardown VAD auto-segmentation.
  - `ModelManagementView`: React UI projection with category filtering, live progress bar, active engine badges, and one-click download/warmup.
  - Automated test suite: 6/6 tests passing in `model_tests.rs` (76 total tests across 10 test suites).
* **Personalization & Context Engine (`src-tauri/src/context/`, `src-tauri/src/personalization/`) [Phase 8 Complete & Verified]**:
  - `Win32ContextCollector`: Native Win32 foreground window, process ID, and git workspace discovery guarded by `PrivacyGate`.
  - `ContextSnapshot`: Immutable, TTL-bounded ($5\text{s}$) context container preventing stale context re-use.
  - `PersonalizationManager`: Declarative `AppStyleMapping` persisted in `%APPDATA%/Dex/personalization.json`.
  - `DictationFormatter`: Dynamic context-aware casing resolution (`DevCaseMode::Auto`).
* **Privacy, Onboarding & Security Hardening (`src-tauri/src/privacy/`, `src-tauri/src/onboarding/`) [Phase 7 Complete & Verified]**:
  - `PrivacyGate`, `DataEgressPolicy`, `SecretRedactor`, `CapabilityResolver`, and `OnboardingWizard`.
* **External Agent Awareness (`src-tauri/src/agents/`) [Phase 6 Complete & Verified]**:
  - `CursorAdapter` & `ClaudeCodeAdapter`: Non-invasive process presence and incremental log tailing.
* **Attention & Activity Timeline Subsystems (`src-tauri/src/activity/`, `src-tauri/src/attention/`) [Phase 5 Complete & Verified]**:
  - `ActivityNormalizer`, `ActivityDeduplicator`, `TimelineStore`, `AttentionPolicy`, and `AttentionDiagnostics`.
* **Voice Assistant Subsystem (`src-tauri/src/voice/router.rs`, `pipeline.rs`) [Phase 4 Complete & Verified]**:
  - `VoiceRouter`: High-performance deterministic pattern matcher (`< 0.05 ms`) routing speech to direct tools.
* **Smart Dictation Pipeline (`src-tauri/src/voice/formatter.rs`, `commands.rs`, `dictionary.rs`) [Phase 3 Complete & Verified]**:
  - `DictationFormatter`, `CommandParser` (backspacing), and `PersonalDictionary`.
* **Voice Foundation Subsystem (`src-tauri/src/voice/`) [Phase 2 Complete & Verified]**:
  - `AudioCaptureHandle`, `VAD`, `AsrEngine` (Vosk), `TextInjector`, and `DictationHUD`.
* **Authoritative Rust Execution Engine (`src-tauri/src/engine/`)**:
  - Dynamic multi-step intent decomposition, plan versioning, and strong-typed event broadcast.

---

## 2. Next Implementation Phases

* **Phase 10 (Proactive Assistance & Pet Presence — P2)**.

---

## 3. Known Limitations & Operating Notes

* **Operating System**: Native Win32 window automation, GDI screen capture, and audio capture are designed for **Windows 10 / 11**.
* **Vosk Model**: The default offline model is loaded from `models/vosk-model-small-en-us-0.15/`.
