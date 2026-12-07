# Project Dex — Engineering Overhaul & Audit Summary

## Overview

This document records the engineering overhaul performed on the `overhaul/engineering-modernization` branch, covering architectural restructuring, security/privacy hardening, crash/panic fixes, performance improvements, and the unified verification harness.

## Key Findings & Fixes

### 1. Security & Privacy Boundaries (P0)
- **Silent Privacy Policy Override (`runtime.rs`, `planner.rs`)**: Both `ExecutionRuntime::run_execution` and `Planner::create_plan` previously instantiated `PrivacyGate::new()` and silently overwrote `local_only_mode = false` and `allow_cloud_egress = true` whenever a cloud API key was configured. Replaced with a shared, read-only `LlmClient::can_dispatch(PrivacyGate::shared())` check that never mutates user privacy policy.
- **Cloud ASR Privacy Bypass (`voice/asr/multi.rs`)**: `MultiAsrEngine::transcribe` dispatched microphone audio to Groq/OpenAI Whisper without checking `PrivacyGate`. Now enforces `!policy.local_only_mode && policy.allow_cloud_egress` before any cloud ASR call, falling back to local Vosk when local-only mode is active.
- **Egress Localhost URL Bypass (`privacy/egress.rs`, `utils.rs`)**: Replaced substring checks (`destination.contains("localhost")`) with strict URL authority/host parsing (`crate::utils::is_local_url`), blocking bypasses such as `https://localhost.evil.com` or `https://evil.com/?q=127.0.0.1`.
- **Self-Engineering Repair Safety Bypass (`skills/mod.rs`)**: `self_engineer_and_test` now runs `validate_script_safety` on both the initial generated script and any LLM-repaired script before execution.
- **Local Bridge Server Hardening (`native/local_bridge.rs`)**: Added a 10-second socket read timeout and explicit `413 Payload Too Large` response for requests exceeding 512 KB.

### 2. Crash & Panic Prevention (P0)
- **UTF-8 Byte-Slice Panics (`utils.rs`, `tools/files.rs`, `tools/terminal.rs`, `engine/agent_loop.rs`, `native/web.rs`)**: Replaced unsafe fixed-offset slicing (`&s[..N]`) with `crate::utils::truncate_str(s, max_bytes)` using `is_char_boundary`.
- **Unicode Case-Folding Panic (`privacy/redaction.rs`)**: Replaced `input.to_lowercase().find("bearer ")` + `&input[pos + 7..]` with token-based ASCII case-insensitive scanning, and expanded detection/redaction to cover `gsk_`, `AIza`, `AKIA`, `nvapi-`, `gho_`, and `xox[baprs]-` tokens.

### 3. Reliability, Test Isolation & Modularity (P1–P2)
- **False-Positive Laya Health Check (`engine/laya.rs`, `commands/settings.rs`)**: Added `LayaEngine::ping()` to probe the remote HTTP endpoint directly without falling back to local heuristics, fixing `test_laya_connection`.
- **Test Isolation (`engine/runtime.rs`, `tests/engine_tests.rs`, `privacy/gate.rs`, `personalization/manager.rs`)**: Added `ExecutionRuntime::new_offline_in_memory()` so `engine_tests` are deterministic regardless of host-machine API keys; removed stray `privacy_test.json` / `personalization_test.json` workspace writes from test constructors.
- **Resource Pooling (`storage/db.rs`, `utils.rs`, `privacy/gate.rs`, `native/memory.rs`, `state/settings.rs`)**: Added `Database::shared()`, `PrivacyGate::shared()`, and `utils::shared_http_client()` to eliminate repeated SQLite connection/schema initialization and HTTP client construction per request.
- **Frontend Modularization (`src/features/settings/`)**: Split the 921-line `SettingsView.tsx` into `providerPresets.ts`, `PrivacySettingsSection.tsx`, `VoiceSettingsSection.tsx`, `ProviderSettingsSection.tsx`, and `LayaSettingsSection.tsx`.
- **Static Analysis**: Resolved all `cargo clippy --all-targets` warnings.

## Verification Workflow

Run the complete native Windows verification suite with:

```powershell
npm run verify
```

Or run individual checks:
- `npm run check:secrets` — Secret pattern scan across tracked/staged files
- `npm run build` — TypeScript type-checking (`tsc`) and Vite production bundle
- `npm test` — Node.js native TypeScript unit tests (`scripts/frontend.test.mts`)
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
- `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 2`
- `cargo test --manifest-path src-tauri/Cargo.toml --tests -j 1` (sequential link to stay within Windows virtual memory limits)
