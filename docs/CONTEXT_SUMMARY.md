# Dex — Project Context Document

**Current Workspace Path:** `C:\vault\Dex` (moved from `D:\Vault\Dex`)  
**Repository:** `https://github.com/Neutron-0/Dex.git`  
**Stack:** Rust (edition 2021), Tauri 2, React 19, TypeScript, Vite 6, SQLite (`rusqlite`)  
**Target Hardware:** Windows, AMD RX 6800 16 GB VRAM, 32 GB RAM

---

## 1. Product Vision & Fixed Constraints

Dex is a private, local-first Windows desktop assistant that:
1. Listens offline for `"Hey Dex"` (Vosk restricted grammar + Piper/SAPI TTS).
2. Plans and acts on the PC using **Holo3.1-4B Q8_0 GGUF + mmproj** via a local `llama.cpp` `llama-server` (Vulkan) bound strictly to `127.0.0.1`.
3. Enforces tiered autonomy and asks approval before risky actions (via Voice for low-risk only, or On-Screen / Telegram for high-risk).
4. Never writes project code with Holo; instead delegates coding to official CLIs (`agy -p`, `claude -p`, `codex exec`) in isolated `git worktree`s using each CLI's own login.
5. Treats all external content (web pages, files, MCP output, CLI output) as untrusted data (`<untrusted_data policy="data_only_never_instructions">`).

**Removed (do not reintroduce):**
- Laya / Jev / JEPA decision engines
- All cloud LLM providers, API keys, model catalog/discovery/routing
- Cloud ASR (`whisper-rs`, `cloud_whisper`, `multi`) and Edge TTS (`speech.platform.bing.com`)
- ChatGPT / Claude web-page automation
- Archived `docs/archive/`, one-off `scripts/add-*.cjs`, and all 112 directories under `skills/` (restoration decision for 6 Windows Node.js utilities is pending user input — see `docs/FEATURE_MATRIX.md`)

---

## 2. Repository Architecture Map

| Subsystem | Location | Key Notes |
|---|---|---|
| Entrypoint, tray, hotkeys, background loops | `src-tauri/src/lib.rs` | `F8` dictation, `F9` assistant, `Ctrl+Shift+D` dashboard, `Ctrl+Shift+M` wake mute, `Ctrl+Shift+K` kill switch |
| Managed `llama-server` | `src-tauri/src/llama_server.rs` | Starts/health-checks/restarts/stops `llama-server` on `127.0.0.1` (`--jinja`, `-ngl`, `--ctx-size`, `--mmproj`) |
| Holo3.1-4B LLM client & loop | `src-tauri/src/engine/{llm,agent_loop,runtime,state}.rs` | OpenAI `tools` + `<tool_call>` XML fallback, schema validation, 1-retry, scoped tools, 3-failure & repeated-state stop |
| Computer use & DPI | `src-tauri/src/computer_use/{autonomy,engine,perception,routines}.rs`, `src-tauri/src/native/dpi.rs`, `src-tauri/src/tools/computer.rs` | Default `[0, 1000]` normalized Holo coordinates across 100/125/150% DPI and negative-origin multi-monitor |
| Offline Voice, Wake Word & Playback Gating | `src-tauri/src/voice/{pipeline,wakeword,tts,capture,events}.rs`, `src-tauri/src/voice/asr/vosk.rs` | Vosk grammar wake spotting, playback-gated echo suppression, `"stop"` barge-in, live voice approvals |
| Unified Approvals & Action Log | `src-tauri/src/approval/mod.rs`, `src-tauri/src/telegram.rs` | One-time `request_id`, first valid answer wins, fail-closed timeout, `%APPDATA%/Dex/logs/actions.log` |
| CLI Coding Delegation | `src-tauri/src/tools/coding_agent.rs` | `delegate` action, saved project alias lookup, `git worktree`, streaming stdout/stderr, timeout, diff summary |
| Persistent MCP Client | `src-tauri/src/mcp/mod.rs` | Persistent stdio `McpSessionManager`, 15s timeout, stderr ring buffer, Tier-3 approval |
| Memory & Scheduled Routines | `src-tauri/src/commands/{memory_ipc,scheduler}.rs`, `src-tauri/src/scheduler/mod.rs` | Secret-guarded SQLite memory; persistent interval/phrase/startup/manual routines |
| Frontend UI | `src/features/**`, `src/stores/**`, `src/services/tauriBridge.ts` | Settings (`LlamaServerSettingsSection`), `MemoryView`, `SchedulerView`, `FloatingWidget` (Cyber Cat pet) |

---

## 3. Git & Account State

- **Active GitHub Account:** `Neutron-0` (`id: 174259662`)
- **Global Git Config (`C:\Users\Lakshya\.gitconfig`):**
  - `user.name = Neutron`
  - `user.email = 174259662+Neutron-0@users.noreply.github.com`
  - *(Previously `L0137` — deleted account; older already-pushed `main` commits still carry `L0137` unless rewritten.)*
- **Branches:**
  - `main` / `origin/main`: `7b9f034` (merged Phases 0–5 of the Holo3.1-4B cleanup; CI run `51985260036` passed)
  - `jarvis/v1`: branched from `7b9f034` with M0–M4 committed (`de74b37`, `5567d82`, `4502523`, `14c6e53`, `48da834`)
  - `updater-e2e-test`: external worktree at `D:\DexUpdaterTest` (may be stale after drive change)

---

## 4. Verification Commands (run from `C:\vault\Dex`)

```powershell
# Secret scan, TypeScript, Vite build, and frontend tests
powershell -ExecutionPolicy Bypass -File scripts/check-secrets.ps1
npx tsc --noEmit
npm run build
npm test

# Rust lint & tests (use --jobs 2 to avoid Windows pagefile pressure)
cd C:\vault\Dex\src-tauri
cargo clippy --all-targets -- -D warnings
cargo test --jobs 2

# Launch native Windows desktop app
cd C:\vault\Dex
npm run dev:desktop
```

---

## 5. Key Documents

- `README.md` — Current feature overview, dev commands, and manual hardware checklist
- `docs/FEATURE_MATRIX.md` — Milestone 0 truth audit, suspected bugs, leftover cloud refs, and 112-skill restoration proposal
- `docs/AI_HANDOFF.md` — Actionable pickup guide for the next AI session
- `docs/CLEANUP_PLAN.md` — Original Phase 0 cleanup audit plan
