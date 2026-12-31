# DEX — System Capabilities & Verification Status

> See [README.md](../README.md) for setup and commands, [BUGS.md](BUGS.md) for the Phase 0 audit register, [HEX_PARITY.md](HEX_PARITY.md) for the Hex integration roadmap (M0–M5), [ARCHITECTURE.md](ARCHITECTURE.md) for system topology, [SECURITY.md](SECURITY.md) for security boundaries, and [PRIVACY.md](PRIVACY.md) for privacy policy enforcement.

**Branch Policy:** One short branch and PR per phase. Merge when gate passes and `Windows Verification CI` is green, tag `main` before each merge, then delete the branch.
**Verification Label Policy:** Code checked only with builds, mocks, fixtures, and CI is labeled **CODE COMPLETE, NOT TESTED LIVE**. Live mic, screen, desktop, and model runs are excluded from this master run.

---

## 0. Master Run Resume Point

- **PR #3 (`ux/assistant-first-redesign`):** Reviewed, screenshot rounds & scorecards removed, merged to `main` (`655857f`, pre-merge tag `pre-pr3-merge`). `Dialog` / `ApprovalModal` programmatic-close & unmount fix carried onto `phase0/code-audit`.
- **Phase 0 (Code Audit):** `CODE COMPLETE, NOT TESTED LIVE` — Full trace and register written to [docs/BUGS.md](BUGS.md) (57 items, every item with severity and phase). Merged PR #4 (`a337167`, pre-merge tag `pre-phase0-merge`).
- **Phase 1 (Setup and wiring):** `CODE COMPLETE, NOT TESTED LIVE` — Merged PR #5 (`c861fa0`, pre-merge tag `pre-phase1-merge`).
- **Phase 2 (Core assistant):** `CODE COMPLETE, NOT TESTED LIVE` — Merged PR #6 (`5ed2da6`, pre-merge tag `pre-phase2-merge`).
- **Phase 3 (Voice and dictation):** `CODE COMPLETE, NOT TESTED LIVE` — Merged PR #7 (`d14abb0`, pre-merge tag `pre-phase3-merge`).
- **Phase 4 (Hex parity):** `CODE COMPLETE, NOT TESTED LIVE` — Merged PR #8 (`6c3c4cc`, pre-merge tag `pre-phase4-merge`).
- **Phase 5 (Simplify):** `CODE COMPLETE, NOT TESTED LIVE` — Added live **Dex is doing / Needs approval / What you can say** summary strip to Assistant Home, removed dead `settings-automations`/`settings-memory` Command Palette links and unreachable `SettingsView` JSX blocks, replaced stale 70B/repo-`skills/` copy and dark hex colors in `SkillsView` + `skills/mod.rs`, surfaced `kill_switch_stop` errors in `AppLayout`, and removed unused dependencies (`enigo`, `tract-onnx`, `tract-linalg`, `clsx`, `tailwind-merge`).
- **Next:** Final verification & one-page report.

---

## 1. Current Operational Capabilities

- **Local Holo3.1-4B Engine (`127.0.0.1`):** Managed `llama-server` (Vulkan) with OpenAI `tools` + XML fallback, schema validation, `[0, 1000]` DPI-aware computer use, unified `ApprovalService` (Voice low-risk / On-Screen / Telegram), emergency kill switch (`Ctrl+Shift+K`), and secret-redacted `actions.log`.
- **CLI Coding Delegation & Persistent MCP:** Delegates coding to `agy` / `claude` / `codex` in isolated `git worktree`s; persistent stdio `McpSessionManager` with 15s timeout and Tier-3 approvals.
- **Voice & Wispr-Flow-Style Dictation:**
  - Vosk grammar wake loop (`"Hey Dex"` / `"stop"` / live voice approvals) with playback-gated echo suppression and late-completion speech output.
  - Local `ParakeetEngine` (`transcribe.cpp`, Vulkan + CPU fallback), 300 ms pre-roll buffer, hold/toggle modes, `Escape` cancel, focus & password-field guards, sequence-safe non-text clipboard restore, 3-layer cleanup (deterministic + `CleanupTaggerV3.1` + optional Holo Polish), Command Mode, snippets, and 7-day searchable dictation history.
- **Assistant-First UI & SQLite Conversation Persistence:** Collapsible assistant-first sidebar, Assistant Home (with live **Dex is doing / Needs approval / What you can say** summary strip), Markdown responses, `Ctrl+K` Command Palette, System/Dark/Light design tokens, categorized Settings, and SQLite-backed conversation history (`conversations` / `conversation_messages`). See [UX_REDESIGN.md](UX_REDESIGN.md).
- **Hex Parity (M1–M5):** Model download/settings/history/capture/meetings UI and CLI/bridge/MCP surfaces are wired; see [HEX_PARITY.md](HEX_PARITY.md) for which rows are `CODE COMPLETE, NOT TESTED LIVE` vs `PARTIAL / CONTRACT ONLY`.

---

## 2. Automated Verification Status

Run locally with MSVC + Vulkan SDK (`npm run verify` / `Windows Verification CI`):
- **Frontend:** `scripts/check-secrets.ps1`, `npx tsc --noEmit`, `npm run build` (0 dev mocks in production `dist/`), and `npm test` (24/24 passing).
- **Rust:** `cargo clippy --all-targets -- -D warnings` and `cargo test --lib -j 2`:
  - `src/lib.rs` unit tests: 197 passed.
  - Integration suites: `activity_tests`, `agent_tests`, `approval_safety_m3_tests`, `browser_bridge_tests`, `computer_use_e2e_tests`, `conpty_terminal_tests`, `context_tests`, `developer_tools_tests`, `dictation_flow_tests` (7 passed), `e2e_integration_tests`, `engine_tests`, `model_tests`, `pet_window_tests`, `privacy_tests`, `proactive_tests`, `security_and_regression_tests`, `smart_dictation_tests` (11 passed), `storage_tests` (3 passed), `uia_som_tests`, `uia_som_tools_tests`, `vlm_perception_tests`, `voice_assistant_tests` (14 passed), `voice_loop_m1_tests` (5 passed), `voice_tests` (7 passed, 1 `#[ignore]` live WASAPI mic test), `wakeword_aec_tests` (2 passed).
- **Hardware-Dependent (`UNVERIFIED` without physical mic/display/live GPU):** Live WASAPI microphone capture, live Parakeet Vulkan/CPU latency on RX 6800, live `SendInput` across desktop apps, and live `Holo3.1-4B` GPU inference.
