# DEX — System Capabilities & Verification Status

> See [README.md](../README.md) for setup and commands, [DESIGN.md](DESIGN.md) for the redesign specification, [HEX_PARITY.md](HEX_PARITY.md) for the Hex integration roadmap (M0–M5), [ARCHITECTURE.md](ARCHITECTURE.md) for system topology, [SECURITY.md](../SECURITY.md) for security boundaries, and [PRIVACY.md](PRIVACY.md) for privacy policy enforcement.

**Branch Policy:** One branch and one PR per phase. Merge when `Windows Verification CI` is green, then delete the branch locally and remotely. Never have more than one open PR.
**Verification Label Policy:** Code checked only with builds, mocks, fixtures, and CI is labeled **CODE COMPLETE, NOT TESTED LIVE**. Live mic, screen, desktop, and model runs are excluded.

---

## 0. Redesign Resume Point

- **Baseline tag:** `pre-redesign` (`5f933e1`). All older `pre-*` tags deleted locally and remotely. Only `pre-redesign` and `v0.3.0` retained.
- **Part B (Repo hygiene):** In progress on `chore/repo-hygiene` — removed `scripts/doc-builder.cjs`, `docs/BUGS.md`, `docs/UX_REDESIGN.md`, merged `docs/SECURITY.md` into root `SECURITY.md`, removed local `dist/` build output, added Cargo/vcpkg caching in `windows-ci.yml`.
- **Part C (Design study):** Next — write `docs/DESIGN.md` with comparative product study, three ASCII wireframe directions, chosen direction, visual tokens, and screen contracts.
- **Remaining phases:** Tokens & component library → Activity line / overlay / summon bar → Chat → Settings & setup → History / automations / remaining screens → Polish loop (3+ rounds) → Frontend code quality → Rust code quality → Unfinished features → CI, docs, final review & one-page report.

---

## 1. Previous Master Run Summary (`5f933e1`, `CODE COMPLETE, NOT TESTED LIVE`)

- **PR #3 (`ux/assistant-first-redesign`):** Merged (`655857f`). `Dialog` / `ApprovalModal` programmatic-close & unmount fix carried forward.
- **Phase 0 (Code Audit):** Merged (`a337167`). 57 items registered (previously in `docs/BUGS.md`, now superseded by this redesign pass).
- **Phase 1 (Setup and wiring):** Merged (`c861fa0`). Setup downloader, server hardening, IPC wiring, prod mock exclusion.
- **Phase 2 (Core assistant):** Merged (`5ed2da6`). Scheduler panic fix, SSE streaming, full schema validation, FIFO approvals, CLI kill-on-timeout.
- **Phase 3 (Voice and dictation):** Merged (`d14abb0`). Voice safety gate, honest cleanup status, dynamic Escape, panic guards, timeouts.
- **Phase 4 (Hex parity):** Merged (`6c3c4cc`). M2–M5 catalog, output pipeline, Capture, Meetings, CLI, MCP server, bridge routes.
- **Phase 5 (Simplify):** Merged (`5f933e1`). Assistant Home summary strip, removed dead nav/JSX and unused deps.

---

## 2. Current Operational Capabilities

- **Local Holo3.1-4B Engine (`127.0.0.1`):** Managed `llama-server` (Vulkan) with OpenAI `tools` + XML fallback, schema validation, `[0, 1000]` DPI-aware computer use, unified `ApprovalService` (Voice low-risk / On-Screen / Telegram), emergency kill switch (`Ctrl+Shift+K`), and secret-redacted `actions.log`.
- **CLI Coding Delegation & Persistent MCP:** Delegates coding to `agy` / `claude` / `codex` in isolated `git worktree`s; persistent stdio `McpSessionManager` with 15s timeout and Tier-3 approvals.
- **Voice & Dictation:** Vosk grammar wake loop (`"Hey Dex"` / `"stop"` / live voice approvals) with playback-gated echo suppression; local `ParakeetEngine` (`transcribe.cpp`, Vulkan + CPU fallback), 300 ms pre-roll, hold/toggle, `Escape` cancel, focus/password guards, sequence-safe clipboard restore, 3-layer cleanup (Layer 2 ONNX inference still incomplete), Command Mode, snippets, 7-day searchable history.
- **Hex Parity (M1–M5):** See [HEX_PARITY.md](HEX_PARITY.md) for `CODE COMPLETE, NOT TESTED LIVE` vs `PARTIAL / CONTRACT ONLY`.

---

## 3. Automated Verification Status

- **Frontend:** `scripts/check-secrets.ps1`, `npx tsc --noEmit`, `npm run build` (0 dev mocks in production `dist/`), `npm test` (24/24 passing on `5f933e1`).
- **Rust:** `cargo clippy --all-targets -- -D warnings`, `cargo test --lib -j 2` + integration suites (passing on `5f933e1`; CI run `52915626635` in progress).
- **Hardware-Dependent (`UNVERIFIED`):** Live WASAPI microphone capture, live Parakeet Vulkan/CPU latency on RX 6800, live `SendInput` across desktop apps, and live `Holo3.1-4B` GPU inference.
