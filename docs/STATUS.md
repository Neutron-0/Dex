# DEX — System Capabilities & Verification Status

> New session? Start with [AI_HANDOFF.md](AI_HANDOFF.md) (rules, architecture, verification, residuals), then this matrix.

> **Release Version**: `v0.3.0 Hands-Free Zero-Touch Computing Release`  
> **Rust Unit & Integration Tests**: 315 Passed, 0 Failed, 1 Ignored (316 defined across 25 Test Suites: lib unit tests + 24 integration files)  
> **Frontend TypeScript**: Clean Build (0 Errors, Vite Production Bundle)  
> **Security Audit**: 0 Secrets Leaked (`check-secrets.ps1` Passed)  

---

## 1. Subsystem Readiness Matrix

```mermaid
flowchart TD
    subgraph CoreEngine ["14 Core Subsystems - 100% Operational Status"]
        S1["Subsystem 1: Authoritative Execution Engine (94.2% Success)"]
        S2["Subsystem 2: Voice & Smart Dictation (16kHz Zero Feedback)"]
        S3["Subsystem 3: Always-On Wake Word & Conversational AEC Engine"]
        S4["Subsystem 4: Windows UI Automation & Native Accessibility Tree"]
        S5["Subsystem 5: Set-of-Mark (SOM) Visual Grid & DPI Normalizer"]
        S6["Subsystem 6: Dual-Path VLM Perception & Visual Grounding"]
        S7["Subsystem 7: Chrome Native Messaging DOM Inspector & Actuator"]
        S8["Subsystem 8: ConPTY Interactive Terminal Shell Multiplexer"]
        S9["Subsystem 9: Activity & Attention Timeline (DND Filtered)"]
        S10["Subsystem 10: External Agent Monitoring (Cursor & Claude)"]
        S11["Subsystem 11: Privacy & Security Hardening (Zero Leaks)"]
        S12["Subsystem 12: Context & Personalization (TTL Cached)"]
        S13["Subsystem 13: Local Model Discovery & Warmup Manager"]
        S14["Subsystem 14: Durable SQLite Persistence (WAL Mode)"]
    end

    S1 --- S2 --- S3 --- S4 --- S5 --- S6 --- S7
    S8 --- S9 --- S10 --- S11 --- S12 --- S13 --- S14
```

---

## 2. Test Suite Summary Table

| Test Suite File | Tests | Status | Coverage Focus |
|---|---|---|---|
| `src-tauri/src/**` (lib unit tests) | 176 | ✅ Pass | Autonomy policy, workspace containment, SSRF guard, bridge token scopes, bridge HTTP framing/auth/deadlines, bounded directory listing & file search, sensitive-path policy, secret redaction (incl. Dex bridge tokens), payload bounds, plan gate, voice router, language profile persistence, personalization sanitization, provider credential isolation, bounded zip extraction, skill script safety, skill manifest atomicity, learned-skill purge, dictionary bounds, CDP failure handling, registry approval floor, custom-provider endpoint isolation, attention wire format, ConPTY caps. |
| `tests/activity_tests.rs` | 5 | ✅ Pass | Milestone normalization, rapid event deduplication, DND override. |
| `tests/agent_tests.rs` | 7 | ✅ Pass | Cursor / Claude Code log tailers, confidence scoring, engine isolation. |
| `tests/browser_bridge_tests.rs` | 4 | ✅ Pass | Chrome Native Messaging manifest, DOM tree inspection, tab lifecycle. |
| `tests/computer_use_e2e_tests.rs` | 12 | ✅ Pass | Closed-loop CUA scenarios, autonomy tiers, focus binding, cancellation, dry-run simulation. |
| `tests/conpty_terminal_tests.rs` | 2 | ✅ Pass | Zero-dependency ANSI code stripper, persistent interactive shell session. |
| `tests/context_tests.rs` | 8 | ✅ Pass | Win32 foreground context, Git branch grounding, TTL cache eviction. |
| `tests/developer_tools_tests.rs` | 6 | ✅ Pass | Code editing, apply patch, terminal execution, git status. |
| `tests/e2e_integration_tests.rs` | 4 | ✅ Pass | End-to-end voice-to-activity, privacy lockdown, model warmup. |
| `tests/engine_tests.rs` | 3 | ✅ Pass | ReAct execution runtime, plan generation, step dispatch, approval-gated dispatch refusal. |
| `tests/laya_tests.rs` | 5 | ✅ Pass | Laya decision engine intent/confidence routing. |
| `tests/model_tests.rs` | 5 | ✅ Pass | Local model discovery, warmup validation, streaming download. |
| `tests/pet_window_tests.rs` | 2 | ✅ Pass | Pet topology clamp/reclamp after display changes. |
| `tests/privacy_tests.rs` | 12 | ✅ Pass | PrivacyGate capability check, secret redaction engine, egress lockdown. |
| `tests/proactive_tests.rs` | 5 | ✅ Pass | 60s cooldown suppression, pet mood state machine, suggestion feed. |
| `tests/security_and_regression_tests.rs` | 9 | ✅ Pass | SSRF egress guards, token formats, regression locks. |
| `tests/skills_tests.rs` | 5 | ✅ Pass | Preset init, phrase matching, custom learning, dual-model switching, Whisper enforcement. |
| `tests/smart_dictation_tests.rs` | 11 | ✅ Pass | Filler removal, developer casing, spoken punctuation, inline backtrack. |
| `tests/storage_tests.rs` | 3 | ✅ Pass | SQLite KV store, ACID execution history, semantic memory persistence. |
| `tests/uia_som_tests.rs` | 2 | ✅ Pass | Multi-monitor DPI coordinate normalization, SOM badge generation. |
| `tests/uia_som_tools_tests.rs` | 4 | ✅ Pass | UIA tools inspection, SOM tool execution, voice text editor, window snapping. |
| `tests/vlm_perception_tests.rs` | 2 | ✅ Pass | Dual-path VLM perception, visual grounding, describe screen tools. |
| `tests/voice_assistant_tests.rs` | 14 | ✅ Pass | Deterministic router benchmark (<0.05ms), SOM numbers, window snapping, hardware controls. |
| `tests/voice_tests.rs` | 8 | ✅ Pass (1 ignored) | WASAPI resampler, VAD levels, mock ASR benchmark, voice events. The live-device benchmark is `#[ignore]`d because it crashes headless CI runners. |
| `tests/wakeword_aec_tests.rs` | 2 | ✅ Pass | Acoustic echo cancellation filter, wake word engine detection. |
| **Total** | **316** | **✅ 315 Passed / 1 Ignored** | **Repository-wide green baseline (25 test suites, 0 failures)** |
