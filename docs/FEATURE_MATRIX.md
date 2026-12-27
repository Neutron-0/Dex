# Dex Feature Matrix & Truth Audit (Milestone 0)

**Branch:** `jarvis/v1` (branched from `main` at `7b9f034`)  
**Latest Windows CI Run:** `51985260036` (`Windows Verification CI` on `main`, `7b9f034`) — **completed: success** (13m42s).

---

## 1. Verification of Suspected Problems

| # | Suspected Problem | Audit Finding | Fix Milestone |
|---|---|---|---|
| 1 | `VoicePipeline::process_wake_chunk` has no caller | **CONFIRMED** — Defined at `src-tauri/src/voice/pipeline.rs:116`, zero callers anywhere in `src-tauri/src/`. No continuous idle listener feeds it. | M1 |
| 2 | `AcousticEchoCanceller::push_speaker_reference` is only called in a test | **CONFIRMED** — Defined at `src-tauri/src/voice/aec.rs:48`, only called in `src-tauri/tests/wakeword_aec_tests.rs`. Piper playback audio is never fed into AEC. | M1 |
| 3 | `parse_voice_approval` is only called in its own test | **CONFIRMED** — Defined at `src-tauri/src/voice/wakeword.rs:112`, only called in `wakeword.rs` `#[cfg(test)]`. Not wired to approval parking. | M3 |
| 4 | Computer tool treats Holo coordinates as normalized only if `normalized` is `true` | **CONFIRMED** — `src-tauri/src/tools/computer.rs:281` defaults `normalized` to `false`, so omitted `normalized` treats Holo `[0, 1000]` coordinates as raw pixels. | M2 |
| 5 | Model server appears to start only from a button | **CONFIRMED** — `LlamaServerManager::shared().start` is only called in `commands::settings::start_llama_server` (`commands/settings.rs:38`), never auto-started on app launch in `lib.rs`. | M1 |
| 6 | MCP client has no visible timeout and discards stderr | **CONFIRMED** — `src-tauri/src/mcp/mod.rs:58` spawns a fresh process per call with `.stderr(Stdio::null())` and loops `reader.lines()` with no timeout. | M5 |

---

## 2. Leftover Cloud-Provider Code & Dead IPC Audit

- **Leftover cloud-provider references**:
  - `src-tauri/src/onboarding/manager.rs:14-22` (`ALLOWED_PROVIDERS` still lists `"xai"`, `"groq"`, `"gemini"`, `"anthropic"`, `"openrouter"`, `"nvidia"`, etc. + test at line 204).
  - `src/services/tauriBridge.ts:298, 579-580` (mock `default_provider: 'groq'` and `https://api.groq.com/openai/v1`).
  - Stale comments referencing Groq/OpenAI in `src-tauri/src/native/web.rs:538` and `src-tauri/src/onboarding/diagnostics.rs:114`.
- **IPC Command Audit**:
  - Every `#[tauri::command]` registered in `src-tauri/src/lib.rs` `generate_handler!` is referenced in `src/` (only `SkillManagerHandle` and `VoicePipelineHandle` are Tauri state types, not commands).

---

## 3. Feature Inventory & Status

| Feature | Entry Point | Full Call Chain | Automated Test | Status |
|---|---|---|---|---|
| **Managed `llama-server` lifecycle** | `SettingsView` -> `LlamaServerSettingsSection` / `lib.rs` | `start_llama_server` -> `LlamaServerManager::start` -> `Command::new(llama-server)` + `/health` | `llama_server::tests::*` | **PARTIAL** (works via UI button; not auto-started on launch; no crash-restart backoff) |
| **Holo3.1-4B native tool calling** | `AgentTurnLoop::run` (`engine/agent_loop.rs`) | `select_scoped_tools` -> `LlmClient::complete_with_tools` -> `parse_holo_tool_response` -> `validate_tool_arguments` -> `ToolRegistry::execute_approved` | `engine::llm::tests::*` | **WORKING** (with live `llama-server` **UNVERIFIED**) |
| **DPI & multi-monitor `[0, 1000]` click** | `ComputerTool::execute` (`tools/computer.rs`) | `ComputerTool` -> `DpiCoordinateNormalizer::holo_to_virtual_desktop_pixel` -> Win32 `SendInput` | `native::dpi::tests::*`, `holo_jarvis_e2e_tests` | **PARTIAL** (requires `normalized: true`; 125% scaling & negative-origin live click **UNVERIFIED**) |
| **Wake word `"Hey Dex"`** | None (unwired) | `WakeWordEngine::process_audio_with_asr` -> `VoicePipeline::process_wake_chunk` (no idle listener) | `wakeword_aec_tests` (synthetic burst only) | **UNWIRED** |
| **Acoustic Echo Cancellation (AEC)** | `VoicePipeline::poll_toggle_silence` / `StopContext::process` | `aec.process_microphone_chunk` filters mic; `push_speaker_reference` never called by `NativeTtsEngine` | `wakeword_aec_tests` | **PARTIAL** (mic path wired; speaker ref **UNWIRED**) |
| **Voice Loop (Dictation / Assistant)** | `F8` / `F9` / Pet click -> `start_dictation` / `start_assistant` | `AudioCaptureHandle` -> `VoicePipeline` -> `VoskEngine` -> `VoiceRouter` / `ExecutionRuntime` -> `ttsService` | `voice_tests`, `voice_assistant_tests` (`test_continuous_listening_dictation_mode` ignored) | **PARTIAL** (PTT/Toggle work; continuous wake->listen->act->speak->stop loop **UNWIRED**; live mic **UNVERIFIED**) |
| **Mute Hotkey** | `Ctrl+Shift+M` (`lib.rs`) / `toggle_wake_word_mute` | `global_shortcut` -> `VoicePipeline::toggle_wake_word_mute` -> emits `voice:wake-mute-toggled` | `wakeword::tests::mute_blocks_detection` | **PARTIAL** (toggles flag, no visible mute indicator on home/pet UI yet) |
| **Desktop Pet (Cyber Cat)** | Tauri `widget` window (`native/pet_window.rs`, `FloatingWidget.tsx`) | `ExecutionEvent` / `VoiceEvent` -> `usePetStore` -> `PetCanvas` | `frontend.test.mts` | **UNVERIFIED** (native Windows DWM visual rendering requires GUI session) |
| **Tool & Tier-3 Approvals** | `AgentTurnLoop::run` -> `ApprovalRequested` | UI `approve_step` OR `telegram::request_approval` (60s timeout -> fail closed) | `holo_jarvis_e2e_tests`, `telegram::tests` | **PARTIAL** (UI + Telegram work; `parse_voice_approval` **UNWIRED**; not unified into one service) |
| **MCP Client (`mcp_call`)** | `ToolRegistry` (`mcp_call`) / `list_mcp_tools` | `McpCallTool` -> `McpClient::run_jsonrpc_session` (spawns fresh process per call, no timeout, discards stderr) | `mcp::tests` | **PARTIAL** (functional schema/Tier-3 gate; no persistent session, no timeout, no stderr capture) |
| **CLI Coding Delegation** | `CodingAgentTool` (`action: "delegate"`) | `git worktree add` -> `agy -p` / `claude -p` / `codex exec` -> `run_worktree_tests` -> `<untrusted_data>` | `coding_agent::tests`, `holo_jarvis_e2e_tests` | **PARTIAL** (no timeout, no progress streaming, no saved project list) |
| **Scheduled Tasks** | `SchedulerView` / `scheduler_manage` tool / `lib.rs` 30s ticker | `Database::shared()` (`kv_store`) -> `take_due_tasks_in` -> `ExecutionRuntime::start_execution` | `scheduler::tests`, `holo_jarvis_e2e_tests` | **WORKING** (live timer run **UNVERIFIED**) |
| **Long-Term Memory** | `MemoryView` / `remember` / `recall` / `list_memories` | `commands/memory_ipc.rs` -> `native::memory` (SQLite) | `storage_tests` | **WORKING** (missing inline edit UI & project/alias categorization) |

---

## 4. Deleted `skills/` Audit & Restoration Proposal (Awaiting User Answer)

Commit `1261326` deleted all **112 directories** under `skills/`. `SkillManager::ingest_catalog_skills()` (`src-tauri/src/skills/mod.rs:474`) scans `skills/` for `<dir>/SKILL.md` plus a runnable sibling script (`.js`, `.ps1`, `.py`).

### Categories Removed (112 total)
1. **Markdown-only / OpenClaw / macOS / Linux-only (59 dirs — NOT restorable on Windows)**:
   `1password`, `apple-notes`, `apple-reminders`, `bear-notes`, `blogwatcher`, `blucli`, `camsnap`, `clawhub`, `coding-agent`, `control-ui`, `diagram-maker`, `eightctl`, `gemini`, `gh-issues`, `gifgrep`, `github`, `gog`, `google-calendar`, `himalaya`, `imsg`, `mcporter`, `meme-maker`, `model-usage`, `nano-pdf`, `node-connect`, `node-inspect-debugger`, `openai-whisper`, `openai-whisper-api`, `openhue`, `oracle`, `ordercli`, `peekaboo`, `python-debugpy`, `sag`, `sherpa-onnx-tts`, `songsee`, `sonoscli`, `spike`, `spotify-player`, `summarize`, `taskflow`, `taskflow-inbox-triage`, `things-mac`, `tmux`, `trello`, `video-frames`, `weather`, `xurl`, etc.
2. **Node.js `.js` + `.toml` skills duplicating Dex's built-in Rust tools or cloud services (47 dirs)**:
   `agent-builder`, `airtable`, `api-tester`, `audio-transcriber`, `blog-writer`, `calendar-assistant`, `citation-finder`, `clipboard-manager`, `code-review`, `codex`, `concept-explainer`, `context-summarizer`, `cron-helper`, `data-visualizer`, `dependency-auditor`, `discord`, `docker-manager`, `document-formatter`, `email-assistant`, `email-drafter`, `env-manager`, `file-finder`, `flashcard-maker`, `git-helper`, `github-issues`, `github-pr`, `gmail`, `linear`, `meeting-notes`, `notion`, `npm-helper`, `obsidian`, `password-generator`, `prompt-optimizer`, `quiz-generator`, `repo-operator`, `research-report`, `screen-control`, `shell-executor`, `skill-creator`, `skill-installer`, `skill-template`, `slack`, `sql-runner`, `summarizer`, `system-monitor`, `telegram`, `todo-manager`, `translator`, `vercel-deploy`, `video-summarizer`, `web-scraper`.
3. **Self-contained Windows-compatible Node.js utility skills (6 candidates to consider restoring)**:
   - `file-organizer` (`skills/file-organizer/file-organizer.js`) — organize local files by extension/date
   - `json-formatter` (`skills/json-formatter/json-formatter.js`) — format/validate local JSON
   - `csv-analyzer` (`skills/csv-analyzer/csv-analyzer.js`) — summarize local CSV files
   - `network-checker` (`skills/network-checker/network-checker.js`) — check local DNS/port/connectivity
   - `process-manager` (`skills/process-manager/process-manager.js`) — inspect/manage Windows processes
   - `secret-scanner` (`skills/secret-scanner/secret-scanner.js`) — scan local files for leaked keys

**Proposal:** Keep the other 106 directories deleted and restore only the 6 self-contained Windows-compatible Node.js skills above (after verifying each `.js` runs cleanly on Windows without external APIs), or keep all 112 deleted if you prefer Dex's built-in Rust tools + MCP/routines instead.
