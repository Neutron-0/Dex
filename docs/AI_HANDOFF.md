# AI Handoff — Dex (`C:\vault\Dex`)

Single-entry briefing for the next AI session after moving the workspace from `D:\Vault\Dex` to **`C:\vault\Dex`**.  
Read `docs/CONTEXT_SUMMARY.md` for the architecture overview and `docs/FEATURE_MATRIX.md` for the feature/truth audit.

---

## 1. First Things To Do In The New Session

The previous chat's command runner was locked to the deleted `d:\Vault\Dex` directory, so **no `git pull`, `git status`, or test command was executed after the move to `C:\vault\Dex`**.

Run these first in `C:\vault\Dex`:

```powershell
cd C:\vault\Dex
git status -s
git branch -vv
git log --oneline -n 10
git pull
```

Confirm:
1. Which branch is checked out (`jarvis/v1` vs `main`).
2. Whether any uncommitted Milestone 5 changes exist in the working tree.
3. That `git config user.name` / `user.email` show `Neutron` / `174259662+Neutron-0@users.noreply.github.com`.

---

## 2. Rules of Work (Do Not Violate)

1. **Stay on `jarvis/v1`** — do **not** commit, merge, or push to `main` unless the user explicitly says so.
2. **Author identity:** commits must use `Neutron <174259662+Neutron-0@users.noreply.github.com>` (the old `L0137` GitHub account was deleted).
3. **Never weaken or delete** tests, approval gates, autonomy tiers, secret redaction, path guards, or SSRF guards.
4. **Never claim hardware-dependent checks passed** without running them live: microphone/WASAPI, speaker/AEC, real-screen DPI clicking, and live Vulkan `Holo3.1-4B` GPU inference must be marked `UNVERIFIED` until manually tested.
5. **One local model only:** `Holo3.1-4B` (`Q8_0` GGUF + `mmproj`) on local `llama-server` (`127.0.0.1`). No cloud LLM APIs or keys. Holo never writes project code (delegate to `agy`, `claude`, `codex` CLIs).
6. **Rust builds/tests on Windows:** always run `cargo clippy --all-targets -- -D warnings` and `cargo test --jobs 2` sequentially (never run two `cargo` commands concurrently — they deadlock on package cache locks).
7. **Pre-commit hook:** runs `scripts/check-secrets.ps1` (do not hardcode secret-like literals like `ghp_...` even in tests; construct synthetic dummies dynamically).

---

## 3. Last Known Verified State (Before Workspace Move)

### Commits on `jarvis/v1` (branched from `main` @ `7b9f034`)
- `de74b37` — `docs(m0): add truth audit and feature matrix on jarvis/v1` (amended to `Neutron-0`)
- `5567d82` — `feat(m1): wire continuous wake loop, Vosk grammar, Piper AEC, and llama-server auto-start` (`cargo clippy` clean; full Rust test suite green: 169 unit + integration suites)
- `4502523` — `feat(m2): default Holo [0,1000] coordinates, add repeated-state stop and routines` (`cargo clippy` clean; 172 unit + integration suites green)
- `14c6e53` — `feat(m3): add unified ApprovalService, voice/Telegram/screen routing, kill switch, and action log` (`cargo clippy` clean; 174 unit + integration suites green)
- `48da834` — `feat(m4): stream CLI delegation with project aliases, timeout, diff summary, and failure classification` (`cargo clippy` clean; 174 unit + integration suites green)

### State of `main` / `origin/main`
- At `7b9f034` (`Windows Verification CI` run `51985260036` succeeded in 13m42s).
- Contains the Phases 0–5 Holo3.1-4B cleanup commits (`0d65d5d`..`7b9f034`), which still have the old `L0137` author. Do **not** force-push/rewrite `main` unless the user explicitly requests it.

### Note on Milestone 5 & 6 Files Present in `C:\vault\Dex`
- During the previous session, Milestone 5 code was written (persistent stdio `McpSessionManager` in `src-tauri/src/mcp/mod.rs`, secret-guarded memory in `src-tauri/src/commands/memory_ipc.rs`, saved/triggered routines in `src-tauri/src/scheduler/mod.rs` & `commands/scheduler.rs`, UI in `MemoryView.tsx` & `SchedulerView.tsx`).
- Frontend checks (`tsc`, `vite build`, `npm test` — 21/21) passed at the end of Milestone 5, while the Rust `cargo clippy` + `cargo test --jobs 2` run was interrupted by a server restart before finishing.
- `C:\vault\Dex\README.md` and `C:\vault\Dex\docs\FEATURE_MATRIX.md` now describe M5/M6 capabilities as implemented — verify `git status` and actual source files before relying on any doc claim.

---

## 4. Known Pending Items & Open Decisions

1. **Verify & commit any uncommitted Milestone 5 changes** in `C:\vault\Dex` after running:
   - `powershell -ExecutionPolicy Bypass -File scripts/check-secrets.ps1`
   - `npx tsc --noEmit; npm run build; npm test`
   - `cd C:\vault\Dex\src-tauri; cargo clippy --all-targets -- -D warnings; cargo test --jobs 2`
2. **Leftover cloud-provider references** flagged in `docs/FEATURE_MATRIX.md`:
   - `src-tauri/src/onboarding/manager.rs:14-22` (`ALLOWED_PROVIDERS` still lists `groq`, `gemini`, `anthropic`, `openrouter`, `nvidia`, `xai`)
   - `src/services/tauriBridge.ts:298, 579-580` (mock `groq` provider/URL)
   - Stale comments in `src-tauri/src/native/web.rs:538` and `src-tauri/src/onboarding/diagnostics.rs:114`
3. **Deleted `skills/` decision (awaiting user):** 112 directories were deleted in `1261326`. Proposal in `docs/FEATURE_MATRIX.md` §4 lists 6 Windows-compatible Node.js utilities (`file-organizer`, `json-formatter`, `csv-analyzer`, `network-checker`, `process-manager`, `secret-scanner`) to optionally restore; keep the rest deleted unless the user asks otherwise.
4. **Already-pushed `L0137` commits on `main`:** user asked why commits showed the deleted account; global `.gitconfig` is now fixed for future commits, and `jarvis/v1` HEAD (`de74b37`) was amended. Confirm with the user whether `main` history should stay as-is.
5. **External worktree:** `D:\DexUpdaterTest` (`updater-e2e-test`) referenced the old `D:` drive; check/prune with `git worktree list` if no longer needed.
6. **Manual hardware acceptance tasks** (listed in `README.md`): live `"Hey Dex"` wake loop, Notepad save, browser-to-Notepad copy, Antigravity launch/delegation, risky file-delete approval rejection/timeout, `"stop"` / `Ctrl+Shift+K` halt, and hostile web page prompt-injection check.

---

## 5. Environment & Pitfalls

- **Path change:** Old commands/scripts may still reference `D:\Vault\Dex`; replace with `C:\vault\Dex` where encountered.
- **PowerShell 5.1:** Do not use `&&` / `||`; chain with `;` and check `$LASTEXITCODE`.
- **Rust edition 2021 / CRLF:** No `let`-chains; nest `if let`.
- **Ignored live-audio test:** `test_continuous_listening_dictation_mode` in `voice_tests.rs` is `#[ignore]` because it requires a physical WASAPI input device.
- **Local binaries observed previously:** `llama-server.exe` (WinGet package on `PATH`), `claude.ps1`, `codex.exe`, `antigravity.ps1` (note: `agy` may not be directly on `PATH` on Windows, so `coding_agent.rs` checks `agy` and falls back to `antigravity`).
- **Vosk model:** `src-tauri\models\vosk-model-small-en-us-0.15`.
