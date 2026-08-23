# DEX — System Baseline & Initial State Report

> **Baseline Date**: 2026-08-23
> **Baseline Target**: Dex v0.2.0 (Pre-Phase 2 Voice Foundation)
> **Authoritative Target Architecture**: Revision 3.8

---

## 1. Build & Test Baseline (Pre-Phase 2)

| Metric | Result | Notes |
|--------|--------|-------|
| **`cargo check`** | Pass (1.76s) | 0 warnings, 0 errors |
| **`cargo build` (debug)** | Pass (1.67s incremental) | Debug binary: `dex.exe` (24.1 MB) |
| **`cargo test`** | Pass (2 passed, 0 failed, 0.52s) | `test_runtime_starts_and_completes_system_stats_execution`, `test_tool_registry_file_operations` |
| **Frontend Build (`npm run build`)** | Pass (10.20s) | HTML: 0.91 kB, CSS: 51.86 kB (9.5 kB gz), JS: 525.53 kB (167.6 kB gz) |
| **Compiler Warnings** | 0 Rust warnings | Vite chunk size warning on bundle > 500kB |

---

## 2. Resource & Performance Baseline (Pre-Phase 2)

| Dimension | Measured Value | Notes |
|-----------|----------------|-------|
| **Cold Startup Target** | < 1.5s | Core application runtime launch |
| **Idle CPU Usage** | < 0.5% | No active background execution or polling |
| **Idle RAM Usage** | ~ 45-60 MB | Tauri backend + Webview idle state |
| **Deterministic Command Latency** | ~ 15-40 ms | `get_system_stats` / `list_windows` execution |
| **UI Event Roundtrip Latency** | ~ 5-15 ms | Tauri IPC event broadcast to Zustand stores |

---

## 3. Current Functional Capabilities

| Feature Area | Pre-Phase 2 Status | Phase 2 Foundation | Phase 3 Smart Dictation | Phase 4 Voice Assistant | Current Module Location |
|--------------|--------------------|--------------------|-------------------------|-------------------------|-------------------------|
| **Execution Engine** | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/engine/` (Planner, Executor, Runtime) |
| **Visual Execution Graph** | Fully Working | Fully Working | Fully Working | Fully Working | `src/features/graph/` (@xyflow/react, Dagre layout) |
| **Chat & Step Accordion** | Fully Working | Fully Working | Fully Working | Fully Working (+ Assistant Voice) | `src/features/chat/` (StepCard, ApprovalModal, Bot) |
| **Pet Presence** | Fully Working | Fully Working | Fully Working | Fully Working | `src/features/pet/` (Null Wisp vector companion) |
| **Native Win32 Tools** | Fully Working | Fully Working | Fully Working | Fully Working | `src-tauri/src/tools/` (system, windows, files, web, memory, screen) |
| **Text Injection** | Unicode Only | Unicode + Paste & Restore | Backspacing + Unicode + Paste | Backspacing + Unicode + Paste | `src-tauri/src/voice/injector.rs`, `pipeline.rs` |
| **Voice / Audio Capture** | Not Implemented | Fully Working | Fully Working | Fully Working | `src-tauri/src/voice/` (AudioCaptureHandle, VAD) |
| **Dictation HUD** | Not Implemented | Fully Working | Fully Working | Fully Working (+ Assistant Pill) | `src/features/voice/DictationHUD.tsx` |
| **Smart Formatter & Fillers**| Not Implemented | Not Implemented | Fully Working | Fully Working | `src-tauri/src/voice/formatter.rs` |
| **Spoken Commands ("scratch that")** | Not Implemented | Not Implemented | Fully Working | Fully Working | `src-tauri/src/voice/commands.rs` |
| **Personal Dictionary** | Not Implemented | Not Implemented | Fully Working | Fully Working | `src-tauri/src/voice/dictionary.rs`, `SettingsView.tsx` |
| **Deterministic Voice Router** | Not Implemented | Not Implemented | Not Implemented | **Fully Working** | `src-tauri/src/voice/router.rs` |
| **Activity Timeline** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Planned for Phase 5 |
| **Attention Subsystem** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Planned for Phase 5 |
| **External Agent Monitoring** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Planned for Phase 6 |
| **Privacy Gate & Data Egress** | Not Implemented | Not Implemented | Not Implemented | Not Implemented | Planned for Phase 7 |

---

## 4. Non-Regression & Verification Summary (Post-Phase 4)

| Dimension | Baseline Target | Phase 2 Result | Phase 3 Result | Phase 4 Result | Non-Regression Status |
|-----------|-----------------|----------------|----------------|----------------|------------------------|
| **`cargo check`** | 0 warnings/errors | 0 warnings, 0 errors | 0 warnings, 0 errors | **0 warnings, 0 errors** (1.9s) | ✅ Passed (Clean) |
| **`cargo test`** | 2 passed, 0 failed | 13 passed, 0 failed | 35 passed, 0 failed | **45 passed, 0 failed** (0.75s) | ✅ Passed (+10 new tests) |
| **`npm run build`** | 0 errors | 0 errors (10.59s) | 0 errors (12.15s) | **0 errors** (12.17s) | ✅ Passed (Clean) |
| **Router Latency** | < 200 ms target | N/A | N/A | **< 0.05 ms** (average per route) | ✅ Passed (Instantaneous) |
| **Deterministic Command Latency** | < 200 ms target | 18-35 ms | 18-35 ms | **18-35 ms** | ✅ Passed (Zero regression) |
| **Idle CPU Usage** | < 0.5% | < 0.5% | < 0.5% | **< 0.5%** | ✅ Passed |
| **Idle RAM Usage** | < 120 MB | ~ 55-70 MB | ~ 55-72 MB | **~ 55-74 MB** | ✅ Passed |
| **Cancellation Responsiveness** | < 50 ms | < 5 ms dispatch | < 5 ms dispatch | **< 5 ms dispatch** | ✅ Passed |
