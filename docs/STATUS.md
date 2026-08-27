# DEX — Current Implementation Status & Roadmap

> **Specification**: Revision 3.8 (True Assistant Expansion)

---

## 1. What is Fully Working & Verified

* **Privacy, Onboarding & Security Hardening (`src-tauri/src/privacy/`, `src-tauri/src/onboarding/`) [Phase 7 Complete & Hardened]**:
  - `PrivacyGate`: Central gatekeeper enforcing signal permissions (`AudioCapture`, `ScreenCapture`, `ForegroundApp`, `WindowTitle`, `SelectedText`, `ClipboardRead`, `WorkspaceInspection`, `AgentObservation`, `CloudProviderEgress`, `Telemetry`) with purpose tags (`ContextRequest`).
  - `DataEgressPolicy`: Last-network-boundary protection intercepting and validating outbound payloads against `local_only_mode`, cloud egress permissions, and data sensitivity tiers.
  - `SecretRedactor`: Zero-dependency, ultra-fast detection and redaction of API keys (`sk-...`, `sk-ant-...`), GitHub tokens, Bearer tokens, private keys, and passwords.
  - `CapabilityResolver`: Dependency-safe resolution of feature flags (e.g. hands-free requires voice; cloud fallback requires non-local mode).
  - `OnboardingManager` & `EnvironmentInspector`: Real-time audio hardware check, Vosk model readiness check, provider health status, coding agent detection, and first-run completion tracking in `%APPDATA%/Dex/onboarding.json`.
  - `OnboardingWizard`: 6-step interactive first-run UI overlay for environment calibration, live provider health, and privacy consent.
  - `SettingsView`: Dynamic privacy permission toggles and ability to rerun the setup wizard at any time.
  - Automated test suite: 12/12 tests passing in `privacy_tests.rs` (69 total test cases passing across the entire project).
* **External Agent Awareness (`src-tauri/src/agents/`) [Phase 6 Complete & Verified]**:
  - `CursorAdapter` & `ClaudeCodeAdapter`: Non-invasive process presence and incremental log tailing (`%APPDATA%/Cursor/logs/<session>`, `~/.claude/daemon.log`, `history.jsonl`, global npm path).
  - `LogTailer`: Rotation- and truncation-resilient incremental log reader bounded to 64KB per poll.
  - `AgentStateResolver`: Pure deterministic confidence scorer (35% process-only, 75% active log, 85% waiting, 90% completion) with automatic evidence expiry.
  - Strict Execution Engine Isolation: Verified zero interaction between agent monitoring and `ExecutionRuntime`.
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

* **Phase 8 (Context Engine & Multi-Modal Window Grounding — P1-B)**.

---

## 3. Known Limitations & Operating Notes

* **Operating System**: Native Win32 window automation, GDI screen capture, and audio capture are designed for **Windows 10 / 11**.
* **Vosk Model**: The default offline model is loaded from `models/vosk-model-small-en-us-0.15/`.
