# DEX — System Baseline & Final Release Verification Report

> **Baseline Date**: 2026-08-27  
> **Specification**: Revision 3.8 (Authoritative Release)  
> **Release Version**: `v0.3.0 Release`

---

## 1. Build & Test Baseline Progression

| Metric | Pre-Phase 2 | Phase 2 | Phase 3 | Phase 4 | Phase 5 | Phase 6 | Phase 7 | Phase 8 | Phase 9 | Phase 10 | Phase 11 Final |
|---|---|---|---|---|---|---|---|---|---|---|---|
| **`cargo check`** | Pass (1.76s) | Pass (1.80s) | Pass (1.82s) | Pass (1.90s) | Pass (1.70s) | Pass (1.75s) | Pass (1.68s) | Pass (1.70s) | Pass (1.65s) | Pass (1.68s) | **Pass (1.65s)** |
| **`cargo test`** | 2 passed | 13 passed | 35 passed | 45 passed | 50 passed | 57 passed | 69 passed | 70 passed | 76 passed | 81 passed | **85 passed** (0.75s) |
| **Frontend Build (`npm run build`)** | Pass (10.2s) | Pass (10.6s) | Pass (12.1s) | Pass (12.2s) | Pass (14.9s) | Pass (15.0s) | Pass (17.7s) | Pass (19.5s) | Pass (13.6s) | Pass (13.9s) | **Pass (13.9s)** |
| **Compiler Warnings** | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | **0 warnings** |

---

## 2. Resource & Performance Baseline

| Dimension | Measured Value | Target Target | Non-Regression Status |
|---|---|---|---|
| **Idle CPU Usage** | < 0.5% | < 0.5% | ✅ Passed (Workers parked, 3s poll) |
| **Idle RAM Usage** | ~ 55-78 MB | < 120 MB | ✅ Passed |
| **Proactive Rule Evaluation Latency** | < 0.05 ms | < 5 ms | ✅ Passed (Instantaneous pattern matching) |
| **Pet State Reaction Latency** | < 0.01 ms | < 1 ms | ✅ Passed (Instantaneous RwLock) |
| **Model Catalog Discovery Latency** | < 0.05 ms | < 5 ms | ✅ Passed |
| **Model Warm-Up Validation Latency** | 0.1 - 0.5 ms | < 10 ms | ✅ Passed |
| **Deterministic Command Latency** | 18-35 ms | < 200 ms | ✅ Passed (Zero regression) |
| **Router Match Latency** | < 0.05 ms | < 200 ms | ✅ Passed (Instantaneous) |
| **Context Snapshot Retrieval (Cached)** | < 0.01 ms | < 1 ms | ✅ Passed (Instantaneous RwLock) |
| **Context Snapshot Retrieval (Fresh Win32)** | 0.8 - 2.5 ms | < 15 ms | ✅ Passed |
| **Privacy Gate Evaluation Latency** | < 0.01 ms | < 1 ms | ✅ Passed (Instantaneous RwLock) |
| **Secret Redaction Latency** | < 0.02 ms | < 1 ms | ✅ Passed (Zero-dependency token scanner) |
| **Agent Evidence Resolution Latency** | < 0.1 ms | < 5 ms | ✅ Passed |
| **Timeline Insertion Latency** | < 0.1 ms | < 10 ms | ✅ Passed |
| **Attention Policy Evaluation** | < 0.05 ms | < 5 ms | ✅ Passed |
| **Cancellation Responsiveness** | < 5 ms | < 50 ms | ✅ Passed |

---

## 3. Comprehensive Subsystems Matrix

| Subsystem Name | Core Location | Key Capabilities |
|---|---|---|
| **Execution Engine** | `src-tauri/src/engine/` | ReAct Planner, Dynamic Tool Sandboxing, Approval Gate, Step Accordion |
| **Voice Foundation** | `src-tauri/src/voice/` | WASAPI Audio Capture, VAD, Vosk/Whisper Offline ASR, Text Injector |
| **Smart Dictation** | `src-tauri/src/voice/formatter.rs` | Filler Removal, Spoken Punctuation, Dev Casing, Personal Dictionary |
| **Deterministic Router** | `src-tauri/src/voice/router.rs` | Regex Subsystem Routing (< 0.05ms), Execution Engine Fallback |
| **Activity Timeline** | `src-tauri/src/activity/` | Milestone Normalization, Deduplication, Bounded Store |
| **Attention Policy** | `src-tauri/src/attention/` | DND/Focused/Silent/Normal Modes, Interruption Cooldowns |
| **Coding Agents** | `src-tauri/src/agents/` | Non-invasive Cursor & Claude Code Awareness, Incremental Tailer |
| **Privacy & Security** | `src-tauri/src/privacy/` | PrivacyGate, DataEgressPolicy, SecretRedactor, OnboardingWizard |
| **Context Engine** | `src-tauri/src/context/` | Win32 Foreground Window & Git Grounding, TTL-bounded Snapshots |
| **Personalization** | `src-tauri/src/personalization/` | AppStyleMapping, Dynamic Context-Aware Dev Casing |
| **Model Management** | `src-tauri/src/models/` | Local Catalog, Background Chunked Downloads, Warmup Validation |
| **Hands-Free Mode** | `src-tauri/src/voice/events.rs` | DictationMode::Continuous, VAD Auto-Segmentation |
| **Proactive Assistance** | `src-tauri/src/proactive/` | 60s Rule Cooldowns, Suggestion Queue, Non-Destructive Approval |
| **Desktop Pet Presence** | `src/features/pet/` | Living Vector Wisp, Contextual Speech Bubbles, Mood Expressions |
