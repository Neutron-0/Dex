# Dex — Local-First Windows Desktop Assistant

Dex is a private, local-first Windows desktop assistant built with **Rust**, **Tauri 2**, and **React**, powered exclusively by **Holo3.1-4B** (`Q8_0` GGUF + `mmproj` vision projector) via a local `llama.cpp` `llama-server` (Vulkan) bound to `127.0.0.1`.

## What Works Today

- **Single Local Model (`Holo3.1-4B` on `127.0.0.1`)**:
  - Auto-starts `llama-server` on launch (when `llama_model_path` is configured), health-checks `/health` every 15s, restarts on crash with exponential backoff (`2s`, `4s`, `8s`), and speaks an error via TTS if it cannot start.
  - Native OpenAI `tools` function calling (`--jinja`) with Holo3.1-4B XML `<tool_call><function=...><parameter=...>` fallback, JSON-schema argument validation, 1-retry correction, and per-step tool scoping.
  - `[0, 1000]` normalized screen coordinates as the **default** coordinate space (`ComputerTool`), mapped across 100%/125%/150% DPI scaling and multi-monitor negative-origin bounds (`DpiCoordinateNormalizer`).
- **Offline Voice Loop (`Vosk` + `Piper` / Windows SAPI)**:
  - Continuous idle microphone listener using restricted Vosk grammar (`["hey dex", "dex", "stop", "cancel", "[unk]"]`).
  - Playback-gated echo suppression: Piper/SAPI TTS playback sets `WakeWordEngine::set_playback_active(true)` so `"hey dex"` is ignored during speech (preventing self-triggering) while `"stop"` barge-in stays active; adaptive NLMS AEC was removed because out-of-process PowerShell/SAPI playback lacks a sample-accurate 16 kHz reference clock.
  - Assistant states (`Idle`, `Listening`, `Thinking`, `Acting`, `Awaiting approval`, `Speaking`) and a clickable `MUTED` badge in the floating pet widget and main header bar.
- **Unified Approvals, Safety & Kill Switch**:
  - Single `ApprovalService` for **Voice**, **On-Screen**, and **Telegram** (locked to `telegram_chat_id`, first valid answer wins, one-time `request_id`, timeout fails closed).
  - Voice approval is allowed **only** for low-risk actions; delete, send, pay, install, shell, MCP, and credential actions require On-Screen or Telegram approval.
  - External text (web pages, files, MCP results, CLI output) is fenced in `<untrusted_data policy="data_only_never_instructions">`.
  - Global hotkeys: `F8` (Dictation), `F9` (Assistant), `Ctrl+Shift+D` (Dashboard), `Ctrl+Shift+M` (Wake Mute), `Ctrl+Shift+K` (Emergency Kill Switch).
  - Readable, secret-redacted local action log at `%APPDATA%/Dex/logs/actions.log`.
- **CLI Coding Delegation**:
  - Holo never writes project code. `coding_agent` (`delegate`) resolves saved project aliases, creates an isolated `git worktree`, streams `agy -p`, `claude -p`, or `codex exec` with a bounded timeout, runs worktree tests, summarizes `git diff --stat`, and classifies not-installed / not-logged-in / rate-limit / hung errors.
- **Persistent MCP, Memory & Routines**:
  - Persistent stdio `McpSessionManager` with 15s per-request timeout, captured `stderr` ring buffer, and relevance-filtered tool schemas (`requires_approval = true`).
  - Secret-guarded long-term memory (`MemoryView`: view, edit, delete, clear), persistent SQLite conversations (`ConversationsView`), and persistent scheduled/triggered **Automations** (`SchedulerView`: interval, phrase, startup, manual).
- **Assistant-First Desktop UI (`Ctrl+K`)**:
  - Collapsible assistant-first navigation (`Assistant`, `Conversations`, `Automations`, `Memory`, `Voice & Dictation`, `Skills`, `Activity`, collapsible `Advanced`, and categorized `Settings`).
  - System/Dark/Light theme tokens, safe Markdown rendering, conversational task-details drawer, and keyboard-first Command Palette (`Ctrl+K`).
- **First-Run Setup & Windows Installers**:
  - Preflight diagnostics verify `llama-server`, Holo3.1-4B GGUF, `mmproj`, microphone, speaker/Piper, screen capture, and Telegram with actionable fixes.
  - Windows installers build via `npm run tauri build` (`Dex_0.3.0_x64-setup.exe` and `Dex_0.3.0_x64_en-US.msi`, unsigned unless `TAURI_SIGNING_PRIVATE_KEY` is set).

## Development & Verification

```powershell
# Secret scan, TypeScript check, Vite build, and frontend tests
powershell -ExecutionPolicy Bypass -File scripts/check-secrets.ps1
npx tsc --noEmit
npm run build
npm test

# Rust lint & all unit/integration tests
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test --jobs 2

# Launch native Windows desktop app
npm run dev:desktop

# Build Windows installers (NSIS + MSI)
npm run tauri build
```

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — System topology and subsystems
- [docs/DESIGN.md](docs/DESIGN.md) — Design study, three-surface architecture, tokens, and screen contracts
- [SECURITY.md](SECURITY.md) — Security policy, `SecretRedactor`, local bridge auth, and workspace containment
- [docs/PRIVACY.md](docs/PRIVACY.md) — `PrivacyGate` permission matrix
- [docs/HEX_PARITY.md](docs/HEX_PARITY.md) — Hex Windows parity matrix (M0–M5)
- [docs/STATUS.md](docs/STATUS.md) — Current capabilities and verification status
- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — Open-source and model licences

## Manual Hardware Verification Checklist (Requires Mic, Display & RX 6800 GPU)

Headless automated tests do **not** exercise live WASAPI microphones, physical Vulkan GPU inference (`Holo3.1-4B-Q8_0.gguf`), or interactive DWM desktop rendering. Run each check by hand in `npm run dev:desktop`:

1. Configure `llama-server`, `Holo3.1-4B-Q8_0.gguf`, and `mmproj` in **Settings**; confirm `/health` turns green.
2. Say `"Hey Dex, what time is it?"` — verify acknowledgement, spoken answer, and return to `Idle`.
3. Ask Dex to open Notepad, type a sentence, and save it to `Documents` (approve low-risk save).
4. Ask Dex to copy text from a browser page into Notepad.
5. Ask Dex to open your project folder in Antigravity (`agy`).
6. Ask Dex to delegate a small fix to `agy` and verify it reports the worktree test result without merging/pushing.
7. Ask Dex to delete a test file — verify voice approval is refused and rejection/timeout blocks deletion.
8. Trigger `"stop"` or `Ctrl+Shift+K` mid-task and verify TTS and active steps halt immediately.
