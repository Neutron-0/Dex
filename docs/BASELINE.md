# DEX — System Baseline & Initial State Report

> **Baseline Date**: 2026-08-23
> **Authoritative Target Architecture**: Revision 3.8

---

## 1. Build & Test Baseline

| Metric | Pre-Phase 2 Baseline | Phase 2 Result | Phase 3 Result | Phase 4 Result | Phase 5 Result |
|---|---|---|---|---|---|
| **`cargo check`** | Pass (1.76s) | Pass (1.80s) | Pass (1.82s) | Pass (1.90s) | **Pass (1.70s)** |
| **`cargo test`** | 2 passed | 13 passed | 35 passed | 45 passed | **50 passed** (0.68s) |
| **Frontend Build (`npm run build`)** | Pass (10.20s) | Pass (10.59s) | Pass (12.15s) | Pass (12.17s) | **Pass (14.90s)** |
| **Compiler Warnings** | 0 warnings | 0 warnings | 0 warnings | 0 warnings | **0 warnings** |

---

## 2. Resource & Performance Baseline

| Dimension | Measured Value | Target Target | Non-Regression Status |
|---|---|---|---|
| **Idle CPU Usage** | < 0.5% | < 0.5% | ✅ Passed (Workers parked) |
| **Idle RAM Usage** | ~ 55-75 MB | < 120 MB | ✅ Passed |
| **Deterministic Command Latency** | 18-35 ms | < 200 ms | ✅ Passed (Zero regression) |
| **Router Match Latency** | < 0.05 ms | < 200 ms | ✅ Passed (Instantaneous) |
| **Timeline Insertion Latency** | < 0.1 ms | < 10 ms | ✅ Passed |
| **Attention Policy Evaluation** | < 0.05 ms | < 5 ms | ✅ Passed |
| **Cancellation Responsiveness** | < 5 ms | < 50 ms | ✅ Passed |

---

## 3. Current Functional Capabilities

| Feature Area | Pre-Phase 2 Status | Phase 2 | Phase 3 | Phase 4 | Phase 5 | Current Module Location |
|---|---|---|---|---|---|---|
| **Execution Engine** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/engine/` |
| **Visual Execution Graph** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src/features/graph/` |
| **Chat & Step Accordion** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src/features/chat/` |
| **Pet Presence** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src/features/pet/` |
| **Native Win32 Tools** | Fully Working | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/tools/` |
| **Voice / Audio Capture** | Not Implemented | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/voice/` |
| **Dictation Formatter** | Not Implemented | Not Implemented | Fully Working | Fully Working | Fully Working | `src-tauri/src/voice/formatter.rs` |
| **Deterministic Router** | Not Implemented | Not Implemented | Not Implemented | Fully Working | Fully Working | `src-tauri/src/voice/router.rs` |
| **Activity Normalization** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | **Fully Working** | `src-tauri/src/activity/normalizer.rs` |
| **Activity Deduplicator** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | **Fully Working** | `src-tauri/src/activity/deduplicator.rs` |
| **Bounded Activity Timeline** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | **Fully Working** | `src-tauri/src/activity/timeline.rs`, `ActivityTimeline.tsx` |
| **Attention Policy & Modes** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | **Fully Working** | `src-tauri/src/attention/policy.rs`, `AttentionDiagnostics.tsx` |
| **Attention Cooldowns** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | **Fully Working** | `src-tauri/src/attention/policy.rs` |
| **External Agent Monitoring** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Planned for Phase 6 |
