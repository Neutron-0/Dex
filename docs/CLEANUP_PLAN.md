# Dex — Cleanup & Local-First Holo3.1-4B Overhaul Plan

**Branch:** `cleanup/holo` (branched from `main` at `466a054`)  
**Date:** 2026-12-26

---

## 1. Verified Baseline (Pre-Cleanup)

| Check | Command | Result |
|---|---|---|
| Secret scan | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-secrets.ps1` | OK (0 findings) |
| TypeScript + Vite build | `npx tsc --noEmit; npm run build` | Passed (0 errors, `23.21s`) |
| Frontend tests | `npm test` (`scripts/run-frontend-tests.mjs`) | **23/23 passed** |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Passed (0 warnings) |
| Rust unit + integration | `cargo test --jobs 2` | **316 defined: 315 passed, 0 failed, 1 ignored** (`test_continuous_listening_dictation_mode`) |

### Key Audit Findings (Truth vs. Claims)
1. **Fake/unrunnable `skills/` dump:** 53 of 112 directories in `skills/` are markdown-only (`SKILL.md` with no script; `execute_skill` just returns the markdown text in `stdout`, with `spotify-player` hardcoded as a special case). 58 directories have `.js` files exporting `module.exports = { main }` with no CLI runner (`require.main`), so `node <script>` exits `0` with empty stdout. Several are macOS-only (`apple-notes`, `apple-reminders`, `bear-notes`, `things-mac`, `peekaboo`, `blucli`, `eightctl`, `openhue`, `sonoscli`, `sag`). Only `SkillManager::initialize_presets()` `.ps1` scripts and `self_engineered` scripts actually execute on Windows.
2. **Stubbed Wake Word & Unwired AEC:** `src-tauri/src/voice/wakeword.rs` only checks RMS energy thresholds (`min_energy_db`), not actual speech recognition for `"Hey Dex"`; neither `WakeWordEngine` nor `AcousticEchoCanceller` is wired into `VoicePipeline` or `lib.rs`.
3. **Free-text JSON parsing in Agent Loop:** `agent_loop.rs` parses JSON from raw LLM text (`parse_agent_decision`) instead of OpenAI-compatible `tools` / Holo3.1 `<tool_call><function=...>` native function calling with schema validation.
4. **Cloud & Laya Bloat:** `engine/laya.rs`, `LayaSettingsSection.tsx`, 8+ cloud LLM providers (`groq`, `openai`, `gemini`, `anthropic`, `openrouter`, `nvidia`, `xai`, `deepseek`, custom cloud), `cloud_whisper.rs`, Edge TTS (`ttsService.ts`), and `models/catalog.rs` multi-model discovery/downloads add complexity and egress surface unrelated to local Holo3.1-4B.
5. **ChatGPT Web Scraping / Typing:** `tools/orchestrator.rs` (`antigravity_to_chatgpt`) and `collaboration/mod.rs` (`OpenAiCompatibleReasoningAdapter`) type into or scrape ChatGPT / delegate via cloud adapters rather than clean local CLI delegation (`agy`, `claude`, `codex`).
6. **One-off patch scripts & archive:** `scripts/add-*.cjs` and `docs/archive/` (including an entire legacy `egui-prototype/` with Vosk DLLs and logs) are dead historical artifacts.
7. **Missing "Jarvis" capabilities:** No managed `llama-server` lifecycle for Holo3.1-4B Q8_0 + mmproj, no Telegram remote approval bot locked to user chat ID, no MCP client, no scheduled tasks runner, and no UI/IPC to view/delete long-term memory.

---

## 2. Inventory & Disposition

### A. Rust Backend Modules (`src-tauri/src/`)

| Path | Action | Reason |
|---|---|---|
| `lib.rs` | **FIX** | Remove Laya/cloud/model-catalog IPCs; wire llama-server lifecycle, wake-word/AEC loop, scheduler, Telegram & MCP state |
| `main.rs` | **KEEP** | Minimal Tauri binary entrypoint |
| `cancel.rs` | **KEEP** | Cooperative task-local cancellation token |
| `logging.rs` | **KEEP** | Rotating file logger |
| `utils.rs` | **KEEP** | Shared HTTP client, URL checks, UTF-8 truncation, capped stream drain |
| `engine/laya.rs` | **DELETE** | Laya decision engine explicitly slated for removal |
| `engine/llm.rs` | **FIX** | Strip all cloud providers; point solely at local `127.0.0.1` `llama-server` (Holo3.1-4B) with native function calling + vision |
| `engine/agent_loop.rs` | **FIX** | Replace `parse_agent_decision` free-text JSON with native function calling + schema validation + 1 retry + scoped tool subset + 3-fail stop |
| `engine/planner.rs` | **FIX** | Simplify to work with Holo3.1-4B local `LlmClient` and reliability order |
| `engine/executor.rs` | **FIX** | Enforce 3-try failure limit, post-action verification, and remote/voice approval routing |
| `engine/runtime.rs` | **FIX** | Wire voice/Telegram approval channels and remove cloud/Laya references |
| `engine/events.rs`, `engine/state.rs`, `engine/mod.rs` | **FIX** | Remove `LayaEngine` re-exports; keep event/state projections |
| `llama_server.rs` (new) | **ADD** | Start, health-check, restart, and stop local Vulkan `llama-server` for Holo3.1-4B Q8_0 + mmproj |
| `models/catalog.rs`, `models/manager.rs`, `models/types.rs`, `models/mod.rs` | **DELETE** | Multi-model catalogue, discovery, and cloud/HF download manager removed |
| `commands/models.rs` | **DELETE** | IPC for removed model catalogue/provider validation |
| `commands/settings.rs` | **FIX** | Remove Laya & cloud provider test commands; add `llama-server` health/restart + Telegram test |
| `commands/voice.rs` | **FIX** | Keep Vosk/Piper/dictation/assistant; add wake-word mute/unmute & status IPC |
| `commands/memory_ipc.rs` | **FIX** | Add `delete_memory` / `clear_memories` IPC so user can view and delete memories |
| `commands/scheduler.rs` (new) | **ADD** | IPC to list, create, toggle, run, and delete scheduled tasks |
| `commands/mcp.rs` (new) | **ADD** | IPC to configure, connect, list tools, and disconnect MCP servers |
| `commands/telegram.rs` (new) | **ADD** | IPC for Telegram approval bot status/test |
| `commands/system.rs`, `execution.rs`, `privacy.rs`, `skills.rs`, `activity.rs`, `agents.rs`, `attention.rs`, `bridge_tokens.rs`, `context.rs`, `onboarding.rs`, `personalization.rs`, `proactive.rs` | **KEEP / FIX** | Keep core IPC; remove dead cloud/Laya fields in `privacy.rs` & `onboarding.rs` |
| `computer_use/autonomy.rs` | **KEEP** | Tier 0–4 autonomy policy & approval rules (extend to cover MCP tools) |
| `computer_use/engine.rs`, `perception.rs`, `mod.rs` | **FIX** | Reliability order (Command/API -> UIA -> Screenshot+Click), post-action verify, 3-try stop |
| `native/dpi.rs`, `native/screen_capture.rs`, `native/win32.rs` | **FIX** | Accurate Holo3.1 `[0, 1000]` coordinate <-> physical multi-monitor DPI mapping with unit tests |
| `native/uia.rs`, `native/som.rs`, `native/vlm_perception.rs` | **KEEP / FIX** | Keep UIA & SOM; align VLM perception with local Holo3.1-4B |
| `native/files.rs`, `native/local_bridge.rs`, `native/memory.rs`, `native/app_windows.rs`, `native/pet_window.rs`, `native/browser_bridge.rs`, `native/cdp_client.rs`, `native/web.rs`, `native/os.rs`, `native/overlay_events.rs` | **KEEP** | Core Windows, security, memory, bridge, and pet window subsystems |
| `voice/asr/cloud_whisper.rs`, `voice/asr/multi.rs`, `voice/asr/whisper.rs` | **DELETE** | Cloud Whisper and multi-ASR routing removed; keep offline Vosk |
| `voice/asr/vosk.rs`, `voice/asr/benchmark.rs`, `voice/asr/mod.rs` | **FIX** | Make offline Vosk the single ASR backend |
| `voice/tts.rs` | **FIX** | Keep offline Piper + Windows SAPI fallback; remove Edge/OpenAI cloud TTS references |
| `voice/wakeword.rs`, `voice/aec.rs` | **FIX** | Replace RMS stub with real offline Vosk-backed `"Hey Dex"` wake word + echo suppression + mute hotkey |
| `voice/pipeline.rs`, `capture.rs`, `commands.rs`, `dictionary.rs`, `events.rs`, `formatter.rs`, `injector.rs`, `metrics.rs`, `profile.rs`, `router.rs`, `vad.rs` | **FIX** | Wire wake word, AEC, full Jarvis loop (wake -> listen -> act -> speak -> barge-in/"stop"), and voice approval |
| `telegram.rs` (new) | **ADD** | Telegram Bot API polling + inline/reply approval locked strictly to configured `chat_id` (timeout = reject) |
| `mcp/mod.rs` (new) | **ADD** | Stdio/HTTP MCP client registering discovered tools into `ToolRegistry` with Tier 3 approval rules |
| `scheduler/mod.rs` (new) | **ADD** | Persistent SQLite scheduled tasks runner (interval/cron/one-shot) |
| `collaboration/mod.rs` | **FIX** | Remove cloud `OpenAiCompatibleReasoningAdapter`; keep structured handoff & verification aligned with local CLI delegation |
| `state/settings.rs` | **FIX** | Replace multi-provider/cloud/Laya fields with `llama_server` (`binary_path`, `model_path`, `mmproj_path`, `port`, `ctx_size`), Telegram (`bot_token`, `chat_id`), MCP servers, wake-word settings |
| `storage/db.rs` | **FIX** | Add `scheduled_tasks` table and `delete_memory` / `clear_memories` helpers |
| `privacy/*`, `terminal/*`, `activity/*`, `agents/*`, `attention/*`, `context/*`, `onboarding/*`, `personalization/*`, `proactive/*` | **KEEP / FIX** | Keep security/privacy gates and core subsystems; remove cloud/Laya leftovers |

### B. Tools (`src-tauri/src/tools/`)

| Tool / File | Action | Reason |
|---|---|---|
| `tools/orchestrator.rs` (`antigravity_to_chatgpt`) | **DELETE / FIX** | Remove ChatGPT web scraping/typing flow (`antigravity_to_chatgpt`); keep generic window focus/clipboard copy-paste if needed |
| `tools/coding_agent.rs` | **FIX** | Delegate strictly via official `agy -p`, `claude -p`, `codex exec` in isolated git worktrees, run tests, treat output as untrusted data |
| `tools/vlm.rs` | **FIX** | Route through local Holo3.1-4B `llama-server` |
| `tools/computer.rs`, `computer_use.rs`, `screen.rs`, `screen_wait.rs`, `som.rs`, `uia.rs`, `window_wait.rs`, `windows.rs`, `system.rs`, `files.rs`, `code.rs`, `git.rs`, `terminal.rs`, `terminal_session.rs`, `browser.rs`, `memory.rs`, `skills.rs`, `text_edit.rs`, `web.rs`, `registry.rs` | **KEEP / FIX** | Core local computer-use, file, terminal, browser, memory, and skill tools; add Holo `[0, 1000]` -> DPI coordinate mapping |

### C. Frontend (`src/`)

| Path | Action | Reason |
|---|---|---|
| `features/settings/LayaSettingsSection.tsx` | **DELETE** | Laya removed |
| `features/settings/ProviderSettingsSection.tsx`, `providerPresets.ts`, `providerSelection.ts` | **DELETE / REPLACE** | Replace cloud provider picker & API key forms with `LlamaServerSettingsSection.tsx` + Telegram + MCP settings |
| `features/models/ModelManagementView.tsx`, `stores/modelStore.ts`, `types/models.ts` | **DELETE** | Multi-model catalogue & download UI removed |
| `services/ttsService.ts`, `services/webSpeechService.ts` | **FIX / DELETE** | Remove Edge/OpenAI cloud TTS & browser WebSpeech cloud fallback; route speech through offline Piper/SAPI IPC |
| `features/memory/MemoryView.tsx` | **FIX** | Wire view & delete buttons to `get_memories` / `delete_memory` |
| `features/scheduler/SchedulerView.tsx` (new) | **ADD** | UI to view, create, toggle, and delete scheduled tasks |
| `features/settings/VoiceSettingsSection.tsx` | **FIX** | Remove cloud ASR/Edge TTS options; keep offline Vosk, Piper, wake word ("Hey Dex"), mute hotkey |
| `features/onboarding/OnboardingWizard.tsx` | **FIX** | Update onboarding for local `llama-server` + Holo3.1-4B + Vosk/Piper |
| `services/tauriBridge.ts`, `services/tauri.ts`, `types/settings.ts` | **FIX** | Sync mocks and TypeScript contracts with cleaned IPC surface |
| `App.tsx`, `layout/AppLayout.tsx`, `layout/Sidebar.tsx`, `features/widget/*`, `features/pet/*`, `features/chat/*`, `features/graph/*`, `features/history/*`, `features/skills/*`, `features/som/*`, `features/voice/*`, `features/settings/{Autonomy,BridgeTokens,Privacy,SystemHealth}Section.tsx` | **KEEP / FIX** | Keep core UI, Cyber Cat pet, graph, chat, approvals, and security views |

### D. Skills (`skills/`)

| Group | Action | Reason |
|---|---|---|
| `skills/` (all 112 dumped OpenClaw/clawhub directories) | **DELETE** | 53 are `SKILL.md`-only (no executable); 58 `.js` files export `{ main }` without CLI entrypoint so `node` does nothing; several are macOS-only (`apple-notes`, `apple-reminders`, `bear-notes`, `things-mac`, `peekaboo`, `blucli`, `eightctl`, `openhue`, `sonoscli`, `sag`). Keep `SkillManager` preset `.ps1` + user/self-engineered Windows scripts. |

### E. Scripts, Docs & Dependencies

| Item | Action | Reason |
|---|---|---|
| `scripts/add-phase2-phase3-tools.cjs`, `add-phase2-uia-som.cjs`, `add-tools.cjs`, `add-voice-phase1.cjs` | **DELETE** | One-off historical patch scripts |
| `docs/archive/**` | **DELETE** | Legacy egui prototype, old walkthroughs, and Vosk DLLs |
| `src-tauri/tests/laya_tests.rs`, `src-tauri/tests/model_tests.rs` | **DELETE** | Tests for deleted Laya and multi-model catalog subsystems |
| `src-tauri/Cargo.toml` (`whisper-rs` optional feature, `confy` if unused) | **FIX** | Keep `vosk`, `cpal`, `rusqlite`, `reqwest`, `tokio`, `tokio-tungstenite` (used by CDP & MCP); audit after Phase 1/3 |
| `README.md`, `docs/*.md` | **FIX (Phase 5)** | Rewrite to reflect only verified local-first Holo3.1-4B + Jarvis capabilities |
