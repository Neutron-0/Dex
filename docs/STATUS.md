# DEX — Current Implementation Status & Roadmap

> **Specification**: Revision 3.8 (True Assistant Expansion)

---

## 1. What is Fully Working & Verified

* **Personalization & Context Engine (`src-tauri/src/context/`, `src-tauri/src/personalization/`) [Phase 8 Complete & Verified]**:
  - `Win32ContextCollector`: Native Win32 foreground window, process ID, and git workspace discovery guarded by `PrivacyGate`.
  - `ContextSnapshot`: Immutable, TTL-bounded ($5\text{s}$) context container preventing stale context re-use.
  - `ContextEngine`: Thread-safe caching, auto-expiry, and invalidation engine.
  - `PersonalizationManager`: Declarative `AppStyleMapping` persisted in `%APPDATA%/Dex/personalization.json`.
  - `DictationFormatter`: Dynamic context-aware casing resolution (`DevCaseMode::Auto`) matching active application.
  - `get_active_context`: Native tool registered in `ToolRegistry` for execution grounding.
  - `ContextInspectorView`: Live UI projection with real-time process, workspace, TTL freshness, and app mapping configuration.
  - Automated test suite: 8/8 tests passing in `context_tests.rs` (70 total tests across project).
* **Privacy, Onboarding & Security Hardening (`src-tauri/src/privacy/`, `src-tauri/src/onboarding/`) [Phase 7 Complete & Verified]**:
  - `PrivacyGate`: Central gatekeeper enforcing signal permissions with purpose tags.
  - `DataEgressPolicy`: Last-network-boundary protection intercepting and validating outbound payloads against `local_only_mode`.
  - `SecretRedactor`: Zero-dependency detection and redaction of API keys, Bearer tokens, private keys, passwords.
  - `CapabilityResolver`: Safe feature flag dependency resolution.
  - `OnboardingWizard`: 6-step interactive first-run setup wizard.
* **External Agent Awareness (`src-tauri/src/agents/`) [Phase 6 Complete & Verified]**:
  - `CursorAdapter` & `ClaudeCodeAdapter`: Non-invasive process presence and incremental log tailing.
  - `LogTailer` & `AgentStateResolver`: Rotation-resilient tailing and deterministic confidence scoring.
  - `AgentMonitorView`: Live agent dashboard.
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

* **Phase 9 (Hands-Free & Model Management — P1)**.

---

## 3. Known Limitations & Operating Notes

* **Operating System**: Native Win32 window automation, GDI screen capture, and audio capture are designed for **Windows 10 / 11**.
* **Vosk Model**: The default offline model is loaded from `models/vosk-model-small-en-us-0.15/`.
