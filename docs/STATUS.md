# DEX — System Capabilities & Verification Status

> See [README.md](../README.md) for setup and commands, [BUGS.md](BUGS.md) for the Phase 0 audit register, [HEX_PARITY.md](HEX_PARITY.md) for the Hex integration roadmap (M0–M5), [ARCHITECTURE.md](ARCHITECTURE.md) for system topology, [SECURITY.md](SECURITY.md) for security boundaries, and [PRIVACY.md](PRIVACY.md) for privacy policy enforcement.

**Branch Policy:** One short branch and PR per phase. Merge when gate passes and `Windows Verification CI` is green, tag `main` before each merge, then delete the branch.
**Verification Label Policy:** Code checked only with builds, mocks, fixtures, and CI is labeled **CODE COMPLETE, NOT TESTED LIVE**. Live mic, screen, desktop, and model runs are excluded from this master run.

---

## 0. Master Run Resume Point

- **PR #3 (`ux/assistant-first-redesign`):** Reviewed, screenshot rounds & scorecards removed, merged to `main` (`655857f`, pre-merge tag `pre-pr3-merge`). `Dialog` / `ApprovalModal` programmatic-close & unmount fix carried onto `phase0/code-audit`.
- **Phase 0 (Code Audit):** `CODE COMPLETE, NOT TESTED LIVE` — Full trace and register written to [docs/BUGS.md](BUGS.md) (57 items, every item with severity and phase). Merged PR #4 (`a337167`, pre-merge tag `pre-phase0-merge`).
- **Phase 1 (Setup and wiring):** `CODE COMPLETE, NOT TESTED LIVE` — Wired `download_parakeet_model`, `cancel_parakeet_download`, `get_parakeet_status`, `unload_parakeet_model`, `download_cleanup_model`, `cancel_cleanup_download`, `get_cleanup_model_status`, `list_mcp_tools`, `get_pending_approvals`, `get_action_log`, `set_dictation_history_retention`, `barge_in_stop`, `add/remove/list_dictation_replacements`, `list_audio_input_devices`, `check_hotkey_conflicts`, `detect_local_paths`. Fixed `VoiceView` snippet `cue` mismatch and `DictationHistoryEntry.final_text` rendering. Added resumable SHA-256 downloader (`downloads.rs`) with fake HTTP server tests, hardened `LlamaServerManager` with stderr tail capture and lifecycle lock + fake process tests, and isolated browser mock data into `tauriMock.dev.ts` excluded from production builds with loud `DEV MOCK MODE` banner.
- **Next:** Phase 2 (Core assistant).

---

## 1. Current Operational Capabilities

- **Local Holo3.1-4B Engine (`127.0.0.1`):** Managed `llama-server` (Vulkan) with OpenAI `tools` + XML fallback, schema validation, `[0, 1000]` DPI-aware computer use, unified `ApprovalService` (Voice low-risk / On-Screen / Telegram), emergency kill switch (`Ctrl+Shift+K`), and secret-redacted `actions.log`.
- **CLI Coding Delegation & Persistent MCP:** Delegates coding to `agy` / `claude` / `codex` in isolated `git worktree`s; persistent stdio `McpSessionManager` with 15s timeout and Tier-3 approvals.
- **Voice & Wispr-Flow-Style Dictation:**
  - Vosk grammar wake loop (`"Hey Dex"` / `"stop"` / live voice approvals) with playback-gated echo suppression and late-completion speech output.
  - Local `ParakeetEngine` (`transcribe.cpp`, Vulkan + CPU fallback), 300 ms pre-roll buffer, hold/toggle modes, `Escape` cancel, focus & password-field guards, sequence-safe non-text clipboard restore, 3-layer cleanup (deterministic + `CleanupTaggerV3.1` + optional Holo Polish), Command Mode, snippets, and 7-day searchable dictation history.
- **Assistant-First UI & SQLite Conversation Persistence:** Collapsible assistant-first sidebar, Assistant Home, Markdown responses, `Ctrl+K` Command Palette, System/Dark/Light design tokens, categorized Settings, and SQLite-backed conversation history (`conversations` / `conversation_messages`). See [UX_REDESIGN.md](UX_REDESIGN.md).
- **M1 UI Gap:** Model download/settings/history screens are tracked in [HEX_PARITY.md](HEX_PARITY.md) under M1.

---

## 2. Automated Verification Status

Run locally with MSVC + Vulkan SDK (`npm run verify` / `Windows Verification CI`):
- **Frontend:** `scripts/check-secrets.ps1`, `npx tsc --noEmit`, `npm run build`, and `npm test` (21/21 passing).
- **Rust:** `cargo clippy --all-targets -- -D warnings` and `cargo test --jobs 2`:
  - `src/lib.rs` unit tests: 176 passed.
  - Integration suites: `activity_tests`, `agent_tests`, `approval_safety_m3_tests`, `browser_bridge_tests`, `computer_use_e2e_tests`, `conpty_terminal_tests`, `context_tests`, `developer_tools_tests`, `dictation_flow_tests` (7 passed), `e2e_integration_tests`, `engine_tests`, `model_tests`, `pet_window_tests`, `privacy_tests`, `proactive_tests`, `security_and_regression_tests`, `smart_dictation_tests` (11 passed), `storage_tests` (3 passed), `uia_som_tests`, `uia_som_tools_tests`, `vlm_perception_tests`, `voice_assistant_tests` (14 passed), `voice_loop_m1_tests` (5 passed), `voice_tests` (7 passed, 1 `#[ignore]` live WASAPI mic test), `wakeword_aec_tests` (2 passed).
- **Hardware-Dependent (`UNVERIFIED` without physical mic/display/live GPU):** Live WASAPI microphone capture, live Parakeet Vulkan/CPU latency on RX 6800, live `SendInput` across desktop apps, and live `Holo3.1-4B` GPU inference.
