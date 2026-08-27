# DEX — Current Implementation Status & Roadmap

> **Specification**: Revision 3.8 (True Assistant Expansion)

---

## 1. What is Fully Working & Verified

* **Proactive Assistance & Pet Presence (`src-tauri/src/proactive/`, `src/features/pet/`, `src/features/proactive/`) [Phase 10 Complete & Verified]**:
  - `ProactiveEngine`: Milestone rule matcher, 60s cooldown enforcement, Attention Mode gating (suppressed in DND), and non-destructive suggestion dispatch.
  - `PetPresenceState`: Living vector wisp with dynamic moods (`celebrating`, `working`, `thinking`, `alert`, `idle`) and reactive speech bubbles.
  - `ProactiveSuggestionsFeed`: Interactive suggestion banner in ChatView with Accept and Dismiss actions.
  - Automated test suite: 5/5 tests passing in `proactive_tests.rs` (81 total tests across 11 test suites).
* **Hands-Free & Model Management (`src-tauri/src/models/`, `src-tauri/src/voice/`) [Phase 9 Complete & Verified]**:
  - `ModelCatalog`, `ModelManager`, `DictationMode::Continuous` (continuous VAD auto-segmentation), `ModelManagementView`.
* **Personalization & Context Engine (`src-tauri/src/context/`, `src-tauri/src/personalization/`) [Phase 8 Complete & Verified]**:
  - `Win32ContextCollector`, `ContextSnapshot`, `PersonalizationManager`, `DictationFormatter` (`DevCaseMode::Auto`), `ContextInspectorView`.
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

* **Phase 11 (Hardening, End-to-End Release & Final Polish — P2)**.

---

## 3. Known Limitations & Operating Notes

* **Operating System**: Native Win32 window automation, GDI screen capture, and audio capture are designed for **Windows 10 / 11**.
* **Vosk Model**: The default offline model is loaded from `models/vosk-model-small-en-us-0.15/`.
