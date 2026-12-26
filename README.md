# Dex — Local-First Windows Desktop Assistant

Dex is a Windows-native AI desktop assistant built with **Tauri 2**, **Rust**, and **React**, powered exclusively by a local **Holo3.1-4B** multimodal model via `llama.cpp` (`llama-server`, Vulkan) on `127.0.0.1`.

## What Works Today

- **Single Local Model (`Holo3.1-4B`)**:
  - Managed `llama-server` lifecycle (`start`, `stop`, `restart`, `/health` check) bound strictly to `127.0.0.1` with Vulkan offload (`-ngl`), `--jinja`, `--ctx-size`, and `--mmproj` vision projector.
  - Native OpenAI `tools` function calling with Holo3.1-4B XML `<tool_call><function=...><parameter=...>` fallback, JSON-schema argument validation, 1-retry correction on invalid output, and per-step tool scoping.
  - `[0, 1000]` normalized screen coordinate mapping across DPI scaling and multi-monitor virtual desktop bounds (`DpiCoordinateNormalizer`).
- **Offline Voice & Desktop Companion**:
  - Offline **Vosk** ASR (`models/vosk-model-small-en-us-0.15`) and offline **Piper** / Windows SAPI TTS (`NativeTtsEngine`).
  - Offline `"Hey Dex"` wake-word phrase spotting (`WakeWordEngine`), NLMS acoustic echo cancellation (`AcousticEchoCanceller`), `"stop"` barge-in, and global mute hotkey (`Ctrl+Shift+M`).
  - Transparent always-on-top **Cyber Cat** desktop pet window synchronized with assistant state.
- **Autonomy, Approvals & External Tools**:
  - Tiered autonomy policy, tool approval gates, DPAPI secret storage, secret redaction, workspace path containment, and SSRF guards.
  - Voice approval parsing (`yes`/`approve`/`no`/`reject`) for low-risk actions and **Telegram Bot** approval locked strictly to your `telegram_chat_id` (no reply = reject) for Tier-3 risky actions.
  - Local stdio **MCP client** (`mcp_call` + `list_mcp_tools`) gated by Tier-3 approval.
  - Reliability loop: direct command/API -> UI Automation -> screenshot + click, stopping after 3 consecutive failed attempts.
  - Persistent **Scheduled Tasks** (`SchedulerView` + background 30s ticker) and viewable/deletable **Long-Term Memory** (`MemoryView`).
- **Coding Delegation**:
  - Holo never writes project code directly; `coding_agent` (`delegate`) invokes official CLIs (`agy -p`, `claude -p`, `codex exec`) in isolated `git worktree`s using each CLI's own login, runs tests, and wraps output in `<untrusted_data>` fences.

## Development & Verification Commands

```powershell
# Frontend typecheck, build, and tests
npx tsc --noEmit
npm run build
npm test

# Launch native Windows desktop app (Vite + Tauri)
npm run dev:desktop

# Secret scan
powershell -ExecutionPolicy Bypass -File scripts/check-secrets.ps1

# Rust lint & tests
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test --jobs 2
```

## Hardware / Manual Verification Notes

Live microphone capture (WASAPI), real-screen GPU inference with `Holo3.1-4B-Q8_0.gguf` + `mmproj`, and interactive desktop pet rendering require a physical Windows audio/display/Vulkan GPU session and are not exercised in headless automated tests.
