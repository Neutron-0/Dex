# DEX — System Baseline & Initial State Report

> **Baseline Date**: 2026-08-27
> **Authoritative Target Architecture**: Revision 3.8

---

## 1. Build & Test Baseline

| Metric | Pre-Phase 2 Baseline | Phase 2 Result | Phase 3 Result | Phase 4 Result | Phase 5 Result | Phase 6 Result | Phase 7 Result | Phase 8 Result | Phase 9 Result | Phase 10 Result |
|---|---|---|---|---|---|---|---|---|---|---|
| **`cargo check`** | Pass (1.76s) | Pass (1.80s) | Pass (1.82s) | Pass (1.90s) | Pass (1.70s) | Pass (1.75s) | Pass (1.68s) | Pass (1.70s) | Pass (1.65s) | **Pass (1.68s)** |
| **`cargo test`** | 2 passed | 13 passed | 35 passed | 45 passed | 50 passed | 57 passed | 69 passed | 70 passed | 76 passed | **81 passed** (0.75s) |
| **Frontend Build (`npm run build`)** | Pass (10.20s) | Pass (10.59s) | Pass (12.15s) | Pass (12.17s) | Pass (14.90s) | Pass (14.96s) | Pass (17.73s) | Pass (19.54s) | Pass (13.65s) | **Pass (13.91s)** |
| **Compiler Warnings** | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | 0 warnings | **0 warnings** |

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

## 3. Current Functional Capabilities

| Feature Area | Pre-Phase 2 | Phase 2 | Phase 3 | Phase 4 | Phase 5 | Phase 6 | Phase 7 | Phase 8 | Phase 9 | Phase 10 | Current Module Location |
|---|---|---|---|---|---|---|---|---|---|---|---|
| **Execution Engine** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/engine/` |
| **Visual Execution Graph** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src/features/graph/` |
| **Chat & Step Accordion** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src/features/chat/` |
| **Pet Presence & Bubbles** | Basic | Basic | Basic | Basic | Basic | Basic | Basic | Basic | Basic | **Fully Working** | `src/features/pet/`, `src-tauri/src/proactive/` |
| **Native Win32 Tools** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/tools/` |
| **Voice / Audio Capture** | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/voice/` |
| **Dictation Formatter** | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/voice/formatter.rs` |
| **Deterministic Router** | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/voice/router.rs` |
| **Activity Timeline** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/activity/` |
| **Attention Subsystem** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/attention/` |
| **Cursor Awareness** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/agents/cursor.rs` |
| **Claude Code Awareness** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/agents/claude.rs` |
| **Privacy Gate & Permissions** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/privacy/` |
| **Data Egress Policy & Redaction**| Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/privacy/egress.rs` |
| **Onboarding & Diagnostics** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/onboarding/` |
| **Context Engine & Grounding** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | `src-tauri/src/context/` |
| **Personalization & App Styling**| Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | `src-tauri/src/personalization/` |
| **Model Management & Warmup** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | `src-tauri/src/models/` |
| **Continuous Hands-Free Mode** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | `src-tauri/src/voice/` |
| **Proactive Suggestions Engine** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | **Fully Working** | `src-tauri/src/proactive/` |
