# Dex Code Audit — Bug & Gap Register (`docs/BUGS.md`)

> **Scope:** Code-only audit (no models downloaded, no live mic/screen/desktop/server runs). Every item is verified against source files on `main` (`655857f`). Items are never called "working" from mocks; completed code fixes are labeled `CODE COMPLETE, NOT TESTED LIVE`.
>
> **Summary of counts:** See each phase table below. Every item carries a **Severity** (`CRITICAL` / `HIGH` / `MEDIUM` / `LOW`) and a **Phase** (`Phase 1`–`Phase 5`).

---

## 1. Critical Runtime, Safety & Contract Bugs

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-001 | Runtime Crash | **CRITICAL** | Phase 2 | `src-tauri/src/lib.rs:150`, `src-tauri/src/lib.rs:655` | Scheduler ticker calls `sched_handle.state::<Arc<crate::engine::ExecutionRuntime>>()`, but `lib.rs:150` manages `ExecutionRuntime` (not `Arc<ExecutionRuntime>`). Tauri panics and kills the scheduler ticker the first time any scheduled task becomes due. |
| BUG-002 | IPC Mismatch | **CRITICAL** | Phase 1 | `src/features/voice/VoiceView.tsx:149-163`, `src-tauri/src/commands/voice.rs:370-382` | `VoiceView` invokes `add_dictation_snippet` and `remove_dictation_snippet` with `{ trigger, expansion }`, but Rust expects `{ cue, expansion }` / `{ cue }`. Every snippet add/remove fails at runtime. |
| BUG-003 | IPC Mismatch | **CRITICAL** | Phase 1 | `src/features/voice/VoiceView.tsx:41,554`, `src-tauri/src/voice/history.rs:48-66` | `VoiceView` types `DictationHistoryEntry` with `.text` and renders `{entry.text}`, but Rust returns `raw_text`, `layer1_text`, `layer2_text`, `final_text` (no `text` field). Dictation history rows render blank. |
| BUG-004 | Security & Safety | **CRITICAL** | Phase 3 | `src-tauri/src/voice/router.rs:163-172`, `src-tauri/src/voice/pipeline.rs:1430` | Voice deterministic routing runs `empty_recycle` (`Clear-RecycleBin -Force`), `sleep_pc`, `lock_pc`, and `self_engineer_skill` through `tools.execute_approved(...)`, bypassing `ApprovalService` for destructive/high-risk actions. |
| BUG-005 | UI / Modal Race | **HIGH** | Phase 0 (PR #3 follow-up) | `src/components/ui/index.tsx:286-320`, `src/features/chat/ApprovalModal.tsx:44-74` | `ApprovalModal` unmounted `<Dialog>` when `open` flipped false (preventing `el.close()` and focus restore), and `Dialog` fired `onClose` even on programmatic `el.close()` (causing `ApprovalModal` to invoke reject after approve). Fixed on this branch. |
| BUG-006 | Stub | **HIGH** | Phase 3 | `src-tauri/src/voice/cleanup.rs:163-179` | `CleanupModelRunner::clean_layer2` loads the ONNX file with `tract_onnx::onnx().model_for_path(&onnx_path)` into `_model`, discards it, sets `loaded = true`, and never executes ONNX inference — only runs `apply_style_punctuation_and_casing`. |
| BUG-007 | Missing Data Contract | **HIGH** | Phase 1 | `src/types/settings.ts:8-34`, `src-tauri/src/state/settings.rs:76-102` | Frontend `AppSettings` omits all 8 dictation settings (`dictation_trigger_mode`, `paste_last_hotkey`, `command_mode_hotkey`, `parakeet_model`, `parakeet_idle_unload_secs`, `dictation_polish_enabled`, `dictation_polish_timeout_ms`, `dictation_history_retention`). Saving settings from UI silently resets them to Rust defaults. |
| BUG-008 | Fake / Mock Leakage | **HIGH** | Phase 1 | `src/services/tauriBridge.ts:1-981`, `vite.config.ts` | Full browser mock fallback state (`mockHistory`, `mockConversations`, fake executions/diagnostics/sessions) is unconditionally compiled into production bundles (`vite build`) with no `import.meta.env.DEV` gate and no unmistakable visual banner when running outside Tauri. |
| BUG-009 | Deleted Assets / Stale Feature | **HIGH** | Phase 5 | `skills/` (deleted in `1261326`), `src/features/skills/SkillsView.tsx`, `src-tauri/src/skills/mod.rs:475-485` | `skills/` catalog directory was deleted, yet `SkillsView` remains in primary navigation and `SkillManager::ingest_catalog_skills` still scans `skills/`, `../skills`, `../../skills`. UI also references "Heavy Reasoning Model (70B)" (`SkillsView.tsx:83`), which no longer exists. |

---

## 2. Unreachable Backend Commands & Missing UI Wiring

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-010 | Unreachable Command | **HIGH** | Phase 1 | `src-tauri/src/commands/voice.rs:264`, `src-tauri/src/lib.rs:922` | `download_parakeet_model` has zero UI callers (and no `tauriBridge.ts` handler). |
| BUG-011 | Unreachable Command | **HIGH** | Phase 1 | `src-tauri/src/commands/voice.rs:256`, `src-tauri/src/lib.rs:921` | `get_parakeet_status` has zero UI callers. |
| BUG-012 | Unreachable Command | **HIGH** | Phase 1 | `src-tauri/src/commands/voice.rs:306`, `src-tauri/src/lib.rs:925` | `download_cleanup_model` has zero UI callers (and no `tauriBridge.ts` handler). |
| BUG-013 | Unreachable Command | **HIGH** | Phase 1 | `src-tauri/src/commands/voice.rs:298`, `src-tauri/src/lib.rs:924` | `get_cleanup_model_status` has zero UI callers. |
| BUG-014 | Unreachable Command | **MEDIUM** | Phase 1 | `src-tauri/src/commands/voice.rs:289`, `src-tauri/src/lib.rs:923` | `unload_parakeet_model` has zero UI callers. |
| BUG-015 | Unreachable Command | **HIGH** | Phase 1 | `src-tauri/src/commands/settings.rs:77`, `src-tauri/src/lib.rs:896` | `list_mcp_tools` has zero UI callers. |
| BUG-016 | Unreachable Command | **HIGH** | Phase 1 | `src-tauri/src/commands/execution.rs:101`, `src-tauri/src/lib.rs:861` | `get_pending_approvals` has zero UI callers. Main screen cannot display pending approvals from voice/Telegram/background runs on load. |
| BUG-017 | Unreachable Command | **MEDIUM** | Phase 1 | `src-tauri/src/commands/execution.rs:96`, `src-tauri/src/lib.rs:860` | `get_action_log` has zero UI callers. |
| BUG-018 | Unreachable Command | **HIGH** | Phase 1 | `src-tauri/src/commands/voice.rs:351`, `src-tauri/src/lib.rs:929` | `set_dictation_history_retention` has zero UI callers. |
| BUG-019 | Unreachable Command | **MEDIUM** | Phase 1 | `src-tauri/src/commands/voice.rs:245`, `src-tauri/src/lib.rs:920` | `barge_in_stop` has zero UI callers (frontend only calls `kill_switch_stop` or `cancel_dictation`). |
| BUG-020 | Unreachable Backend API | **HIGH** | Phase 1 | `src-tauri/src/voice/dictionary.rs:152-182` | `add_replacement` / `get_replacements` exist in Rust `PersonalDictionary`, with no Tauri IPC commands and no UI. |
| BUG-021 | Missing Control | **HIGH** | Phase 1 | `src/features/voice/VoiceView.tsx`, `src/features/settings/VoiceSettingsSection.tsx` | No Polish toggle (`dictation_polish_enabled`) or timeout control (`dictation_polish_timeout_ms`) anywhere in the UI. |
| BUG-022 | Missing Control | **HIGH** | Phase 1 | `src/features/voice/VoiceView.tsx`, `src/features/settings/SettingsView.tsx` | No UI controls for `dictation_trigger_mode` (hold vs toggle), `paste_last_hotkey`, `command_mode_hotkey`, `parakeet_model`, or `parakeet_idle_unload_secs`. |
| BUG-023 | Missing Feature (Dynamic) | **HIGH** | Phase 1 | `src-tauri/src/lib.rs:451-645` | `AppSettings.hotkey` is never read at startup (`Ctrl+Shift+D` is hardcoded). Assistant hotkeys (`F9`, `Alt+A`, `Ctrl+Shift+A`) are hardcoded. No hotkey conflict check IPC exists. |
| BUG-024 | Dead Nav / Route Mismatch | **MEDIUM** | Phase 5 | `src/components/CommandPalette.tsx:212-213`, `src/features/settings/SettingsView.tsx:62-70` | Command Palette links to `settings-automations` and `settings-memory`, which were removed from `CATEGORIES` in `SettingsView.tsx` (lines 480-513 are dead JSX). Clicking them silently lands on `general`. |

---

## 3. Hidden Setup Steps, Model Downloads & Server Lifecycle

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-025 | Hidden Setup Step | **HIGH** | Phase 1 | `src-tauri/src/voice/asr/parakeet.rs:391-450` | `download_parakeet_model` has no progress event stream, no HTTP `Range` resume support (overwrites `.partial` from byte 0), and no cancellation token. |
| BUG-026 | Hidden Setup Step | **HIGH** | Phase 1 | `src-tauri/src/voice/cleanup.rs:277-370` | `download_cleanup_model` has no progress event stream, no HTTP `Range` resume support, and no cancellation token. |
| BUG-027 | Hidden Setup Step | **HIGH** | Phase 1 | `src/features/onboarding/OnboardingWizard.tsx:380-430` | Setup wizard asks users to manually paste `C:\Models\Holo3.1-4B-Q8_0.gguf` and `mmproj` paths with no auto-detection, no download UI, no progress/resume/checksum, and no microphone/device selector. |
| BUG-028 | Hidden Setup Step | **HIGH** | Phase 1 | `src-tauri/src/lib.rs:103`, `src-tauri/src/voice/asr/vosk.rs:52` | `lib.rs` hardcodes relative `models/vosk-model-small-en-us-0.15` (ignores `%APPDATA%/Dex/models/...` when launched outside repo CWD). `vosk.rs` error tells users to visit a non-existent "Local Models tab". |
| BUG-029 | Swallowed Error | **HIGH** | Phase 1 | `src-tauri/src/llama_server.rs:160-198` | `llama-server` spawns with `stdout(Stdio::null())` and `stderr(Stdio::null())`. On startup crash, user only gets `"llama-server exited unexpectedly during startup"` with zero stderr diagnostics. |
| BUG-030 | Race | **MEDIUM** | Phase 1 | `src-tauri/src/llama_server.rs:135-232` | `LlamaServerManager::start` and `restart` have no async mutex serializing concurrent lifecycle calls; simultaneous clicks can race and leak a child process. |
| BUG-031 | Stale / Hidden Error | **MEDIUM** | Phase 1 | `src-tauri/src/lib.rs:675-735` | `llama-server` auto-start and crash-restart loop never emits a status event to the frontend when startup fails or restarts exhaust. |
| BUG-032 | Unwired Helper / UX | **MEDIUM** | Phase 1 | `src/features/settings/LlamaServerSettingsSection.tsx:32-36` | `refreshStatus()` silently swallows errors and doesn't display `status.last_error`. |

---

## 4. Core Assistant, Tool Calling, Computer Use & Delegation

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-033 | Missing Capability | **HIGH** | Phase 2 | `src-tauri/src/engine/llm.rs:230-280` | `LlmClient` has no SSE streaming (`stream: true`) support; chat and execution wait for the full completion before emitting any text. |
| BUG-034 | Incomplete Validation | **MEDIUM** | Phase 2 | `src-tauri/src/engine/llm.rs:592-645` | `validate_tool_arguments` only checks `required` and top-level `type`; it ignores `enum`, `minimum`/`maximum`, `minLength`/`maxLength`, and nested array/object constraints. |
| BUG-035 | Race / Resource Leak | **MEDIUM** | Phase 2 | `src-tauri/src/engine/agent_loop.rs:540-565` | Telegram approval polling task (`tokio::spawn`) is not cancelled when the user approves/rejects on-screen or cancels the execution; it continues polling Telegram for 60s. |
| BUG-036 | Arbitrary Selection Race | **MEDIUM** | Phase 2 | `src-tauri/src/approval/mod.rs:195-210` | `resolve_voice_transcript` picks `guard.keys().next().cloned()` (arbitrary `HashMap` iteration order) if more than one approval request is pending. |
| BUG-037 | Non-deterministic Timeout | **MEDIUM** | Phase 2 | `src-tauri/src/engine/agent_loop.rs:552-575` | Telegram approval timeout is hardcoded to 60s while the on-screen approval deadline is 300s; timeout mismatch isn't surfaced to the user or configurable. |
| BUG-038 | Resource Leak | **MEDIUM** | Phase 2 | `src-tauri/src/tools/coding_agent.rs:640-655` | When a delegated CLI (`agy`/`claude`/`codex`) times out, `child.kill()` is not called before returning `Err`, leaving a runaway child process inside the worktree. |
| BUG-039 | Verification Gap | **MEDIUM** | Phase 2 | `src-tauri/src/computer_use/engine.rs:67-180` | Computer-use `execute_action` uses `max_retries = 2` (3 attempts) for dispatch failures, but non-idempotent input primitives break on attempt 1 without recording a unified 3-failure stop across sequential `computer_use` turns in `agent_loop.rs` (`consecutive_failures >= 3` handles tool errors only, not `verified: false` outcomes returned as `Err`). |
| BUG-040 | Missing Cancel Propagation | **MEDIUM** | Phase 2 | `src/features/chat/ChatView.tsx` | Verify streaming cancellation and chat message persistence when user cancels mid-stream or switches conversations during an active execution. |

---

## 5. Voice Loop & Dictation

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-041 | Swallowed Error / Global Capture | **HIGH** | Phase 3 | `src-tauri/src/lib.rs:563-580` | `Escape` is registered globally at startup (stealing `Esc` from every Windows app even when idle) and ignores `VoiceState::Transcribing`/`Routing` (can only cancel while `Listening`). Should be dynamically registered only while an active voice session exists. |
| BUG-042 | Swallowed Error / No Panic Guard | **HIGH** | Phase 3 | `src-tauri/src/lib.rs:475-505` | Hold-to-talk release handler in `lib.rs` calls `ctx.process().await` without `AssertUnwindSafe(...).catch_unwind()` (unlike `commands/voice.rs:stop_inner`), so a panic bricks the voice state machine until restart. |
| BUG-043 | Missing Timeout & Cancel Check | **HIGH** | Phase 3 | `src-tauri/src/voice/pipeline.rs:948-960` | Command Mode calls `llm.answer_conversational_query(&prompt, "")` with no deadline timeout and no `cancel_requested` check after `await`. |
| BUG-044 | Missing Cancel Check | **MEDIUM** | Phase 3 | `src-tauri/src/voice/pipeline.rs:1182-1205` | Voice Assistant conversational query does not check `cancel_requested` after `await` before emitting `AssistantActionCompleted` / speaking output. |
| BUG-045 | Swallowed Error / Busy Loop | **MEDIUM** | Phase 3 | `src-tauri/src/lib.rs:760-775` | Wake-word loop retries `ensure_wake_listener_started()` every 120ms forever with zero backoff or error reporting when no microphone is available. |
| BUG-046 | Swallowed Error | **LOW** | Phase 3 | `src-tauri/src/lib.rs:790-798` | Wake-word `"hey dex"` handler discards `start_session` errors with `let _ =`. |
| BUG-047 | Stale / Unbounded Error | **MEDIUM** | Phase 3 | `src-tauri/src/lib.rs:513-560,802` | Hotkey registration errors for `paste_last_hotkey`, `command_mode_hotkey`, `Escape`, and `Ctrl+Shift+K` kill switch are discarded (`let _ =`). |

---

## 6. Swallowed Errors in Frontend

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-048 | Swallowed Error | **MEDIUM** | Phase 1 | `src/features/voice/VoiceView.tsx:83-90,285,379,386,393,418` | `get_wake_word_status`, `list_dictation_snippets`, `search_dictation_history`, `toggle_wake_word_mute`, and `updateProfile` swallow errors with `.catch(() => ...)` instead of showing an error banner or retry state. |
| BUG-049 | Swallowed Error | **MEDIUM** | Phase 5 | `src/features/settings/VoiceSettingsSection.tsx:47,62,145,157,169,185,366` | TTS probes, profile updates, and dictionary term removals swallow rejections silently. |
| BUG-050 | Swallowed Error | **MEDIUM** | Phase 5 | `src/features/settings/PrivacySettingsSection.tsx:25`, `src/features/attention/AttentionDiagnostics.tsx:99`, `src/features/context/ContextInspectorView.tsx:237` | Settings/mode/mapping mutations swallow errors without surfacing inline feedback. |
| BUG-051 | Swallowed Error | **LOW** | Phase 5 | `src/layout/AppLayout.tsx:145,156,352,392`, `src/features/chat/ChatView.tsx:355`, `src/features/widget/FloatingWidget.tsx:63,99,192,445,466,554` | Background invokes and event subscriptions silently ignore failures (notably `kill_switch_stop` at `AppLayout.tsx:392`). |

---

## 7. Hex Parity Gaps (tracked in `docs/HEX_PARITY.md`)

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-052 | Missing / Backend Only | **HIGH** | Phase 4 | `docs/HEX_PARITY.md` §1 (M1 & M2) | Missing or backend-only: mic selector & level meter, configurable shortcuts + conflict check, hold/toggle switch, language & Polish UI, replacements & snippets UI, per-app profiles UI, full dictation history screen (search, raw vs cleaned, copy, re-paste, delete, clear, retention), dynamic Escape scoping, paste-last UI, speech model picker + custom `.gguf` import, streaming partials, ordered output pipeline + sandboxed scripts, Command Mode settings/status UI. |
| BUG-053 | Missing | **HIGH** | Phase 4 | `docs/HEX_PARITY.md` §2 (M3) | Missing: area/window/full-screen screenshot capture, copy/save/7-day opt-in screenshot history, still image editor (pen, arrow, box, text, redact, crop), screen OCR, standalone screen recording (off by default + visible indicator), annotate (draw + narrate bundle). |
| BUG-054 | Missing | **HIGH** | Phase 4 | `docs/HEX_PARITY.md` §3 (M4) | Missing: meeting recorder (mic + WASAPI loopback, off by default, consent gate), local meeting transcript + speaker labels + notes + search, audio/video file transcription (WAV, MP3, FLAC, OGG, M4A/MP4). |
| BUG-055 | Missing / Backend Only | **HIGH** | Phase 4 | `docs/HEX_PARITY.md` §4 (M5) | Missing or backend-only: `dex` control CLI, authenticated local HTTP API endpoints for dictation/meetings/capture (`127.0.0.1:32123`), `dex mcp` read-only stdio MCP server mode, assistant tools for OCR/meetings with `<untrusted_data>` fencing. |

---

## 8. Visual Consistency, Dead Code & Simplification

| ID | Category | Severity | Phase | Location | Finding |
|---|---|---|---|---|---|
| BUG-056 | Theme Parity / Dead Styling | **MEDIUM** | Phase 5 | `SkillsView.tsx` (16), `ContextInspectorView.tsx` (13), `InspectorDrawer.tsx` (12), `AgentMonitorView.tsx` (10), `AttentionDiagnostics.tsx` (9), `OnboardingWizard.tsx` (8), `ExecutionNode.tsx` (6), `LlamaServerSettingsSection.tsx` (6), `FloatingWidget.tsx` (3), `ExecutionGraph.tsx` (3), `StepCard.tsx` (3), `HistoryView.tsx` (2), `SystemHealthSection.tsx` (2), `BridgeTokensSection.tsx` (1) | Hardcoded dark hex surfaces (`bg-[#0e0f17]`, `bg-[#151622]`, etc.) break light theme contrast and duplicate design tokens. |
| BUG-057 | Main Screen Focus / Simplification | **MEDIUM** | Phase 5 | `src/features/chat/ChatView.tsx`, `src/layout/Sidebar.tsx`, `src/layout/AppLayout.tsx` | Main screen should prominently show (1) what Dex is doing, (2) what needs approval (live banner/queue backed by `get_pending_approvals`), and (3) what the user can say (concise voice/text prompt hints). Pages that do nothing or have no backing assets (e.g., deleted `skills/` catalog) should be simplified or removed. |
