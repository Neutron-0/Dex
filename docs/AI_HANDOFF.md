# AI Handoff — Dex

Single-entry briefing for the next AI/human session. Read this first, then
`docs/STATUS.md` for the subsystem matrix and `docs/ENGINEERING_AUDIT.md`
for the hardening-round history.

Last verified state: **tip `aef4ffd`** on `origin/main`, working tree clean,
CI run `49371798219` success. Tests: **316 Rust defined (176 lib unit + 140
integration), 315 passed / 1 ignored** (ignored = live audio-device test);
**22/22 frontend** units. Current IPC surface: **82 commands, 11 event
streams**. App version **v0.3.0** (public repo `Neutron-0/Dex`).

---

## 1. Hard rules (do not violate)

1. **Never launch the app** (`dex.exe`, test binaries that open a GUI, GUI
   drivers) unless the user explicitly lifts this. All verification so far
   is code-reading + tests + CI. This blocks updater E2E install/relaunch,
   release-build GUI verification, and the 12 h soak — all still pending
   user action, not code defects.
2. **Always run `cargo clippy --all-targets -- -D warnings` before pushing**
   (from `src-tauri/`). Clippy noise from PowerShell is normal; judge by
   exit code (`CLIPPY=0`).
3. **`cargo test --jobs 2`** on this box (pagefile pressure otherwise,
   os error 1455). Full suite takes ~10–20 min; CI mirrors it (~15 min).
4. Files are **CRLF**; Rust edition 2021 (no let-chains — nest `if let`).
5. Commit in logical batches (Rust security/honesty, frontend, docs) with
   detailed bodies; the pre-commit hook runs `scripts/check-secrets.ps1`.
6. Keep docs truthful in the same commit as behavior changes — especially
   test counts, tool ids, approval behavior, and the IPC catalog
   (`docs/IPC.md` + README catalog are generated; see §6).

## 2. What Dex is

Windows desktop computer-use assistant (Tauri 2 + React 19 + Rust):
LLM-planned or ReAct-loop executions over a 49-tool registry, with
autonomy tiers + human approval gates, voice dictation/assistant
(Vosk/Whisper cloud/local, neural TTS), external-agent awareness
(Cursor/Claude Code log tailing), a local HTTP bridge for scripts
(loopback, scoped tokens), skills (presets + catalog + learned/self-
engineered), and a floating Cyber Cat pet widget (3-window app:
`main` dashboard, `widget` pet, `overlay` SOM badges).

## 3. Architecture map (where things live)

| Area | Path |
|---|---|
| App entry, window/tray/hotkey setup, handler registration | `src-tauri/src/lib.rs` (82-command `generate_handler!` ~line 492) |
| Execution runtime ( lifecycle, approval parking, panic recovery) | `src-tauri/src/engine/runtime.rs`, `agent_loop.rs`, `executor.rs`, `planner.rs`, `state.rs`, `events.rs` |
| Autonomy tiers + classification | `src-tauri/src/computer_use/autonomy.rs` |
| Computer-use engine (observe→act→verify) | `src-tauri/src/computer_use/engine.rs`, `perception.rs` |
| Tools (registry owns approval enforcement) | `src-tauri/src/tools/registry.rs`, one file per tool family |
| Local bridge (HTTP framing/auth/capture) | `src-tauri/src/native/local_bridge.rs` |
| Files + sensitive-path policy | `src-tauri/src/native/files.rs` (`path_is_blocked`, `read_verified`/`write_verified`) |
| Win32 primitives (input, windows, launch) | `src-tauri/src/native/win32.rs` |
| Screen capture / SOM / UIA / CDP | `src-tauri/src/native/screen_capture.rs`, `som.rs`, `uia.rs`, `cdp_client.rs` |
| Privacy gate + egress + redaction | `src-tauri/src/privacy/{gate,egress,redaction,types}.rs` |
| Settings (dual-store: SQLite authoritative + confy mirror) | `src-tauri/src/state/settings.rs`; DB in `src-tauri/src/storage/db.rs` |
| Skills engine | `src-tauri/src/skills/mod.rs` (`SkillManager::shared()` — single instance) |
| Voice pipeline/ASR/capture/TTS/router | `src-tauri/src/voice/**`, `src-tauri/src/engine/laya.rs` |
| Agents awareness | `src-tauri/src/agents/{tailer,resolver,monitor,cursor,claude}.rs` |
| Activity timeline/dedup/bus | `src-tauri/src/activity/**` |
| Onboarding/preflight/context | `src-tauri/src/onboarding/**`, `src-tauri/src/context/**` |
| Pet window native side | `src-tauri/src/native/pet_window.rs`, `app_windows.rs` |
| Frontend stores | `src/stores/*.ts` (zustand; execution/chat/graph are the event projections) |
| Frontend features | `src/features/**` (chat, graph, settings, skills, voice, widget, som, agents, context, models, memory, history, timeline, onboarding, proactive) |
| Browser-preview mocks (must mirror Rust contracts) | `src/services/tauriBridge.ts` |
| IPC typed wrappers | `src/services/tauri.ts` |

## 4. Safety model invariants (the load-bearing decisions)

- **Effect over alias**: the same physical action gets the same tier no
  matter which tool/primitive name carries it (launch allowlist, Tier 3
  for drag/select/copy/resize/delete-text via every door).
- **Registry owns approval**: plain `execute` refuses Tier 3/tool-gated
  calls; executor re-derives approval at dispatch and requires an
  approval record. Tier 3 = always ask, Tier 4 = blocked (no sandbox).
  Autonomy ceiling is configurable only up to Tier 2.
- **Dry-run structurally cannot actuate** (separate simulation path, no
  tool registry parameter).
- **Foreground binding**: synthetic input goes to the foreground window;
  the engine binds focus via explicit `focus_window`/`switch_window`
  and refuses to type after drift. Dictation injection checks the
  session-start HWND.
- **Workspace containment**: process CWD is the authorized workspace.
  Reads/list/search/git are Tier 0 only inside it, Tier 3 outside.
  `path_is_blocked` (deny names incl. `.env`, `*.token`, browser stores,
  ADS, trailing-dot aliases, canonical re-check) guards all file tools;
  file I/O is handle-verified against the resolved path.
- **Secrets**: egress boundary blocks secret-bearing payloads to
  non-local destinations (`SecretRedactor` incl. delimiter-embedded
  forms + `dex_` bridge tokens). Provider keys never cross a provider
  switch; `gsk_` under grok/xai reroutes to Groq everywhere (chat path
  included).
- **Self-engineered skills never auto-run**: generation registers only;
  execution is a separate approval-gated step whose dialog previews the
  script (path + fingerprint + excerpt).
- **Bridge**: loopback only, per-request token auth (goal/read/full
  scopes), strict HTTP framing, deadline/bounded everything;
  `/api/app` launches friendly aliases only.
- **Cancellation**: cooperative token (`src-tauri/src/cancel.rs`,
  task-local) checked between phases and inside long loops; voice cancel
  also cancels a started execution. Panic isolation exists at runtime,
  registry, and agent-loop layers — release uses `panic = "unwind"` so
  supervision is real.
- **Optimistic UI truthfulness**: stores roll back to the last
  *confirmed* backend value; failed loads are never written back as
  defaults; loads are sequence-guarded; history cannot hijack a live run.

## 5. Verification (run all before pushing)

```powershell
cd src-tauri
cargo clippy --all-targets -- -D warnings   # must exit 0
cargo test --jobs 2                          # 316 defined, 315 passed, 1 ignored
cd ..
npx tsc --noEmit                             # 0
npm test                                     # 22/22
powershell -File scripts/check-secrets.ps1   # OK
node <tmp>/check_ipc_docs.cjs                # 82/82 (script lives outside repo; recreate if missing — see docs/IPC.md structure)
gh run list --limit 1                        # CI on tip must conclude success
```

Counts in `README.md`, `docs/STATUS.md`, `docs/VERIFICATION.md`,
`docs/FEATURE_AUDIT.md`, and `scripts/doc-builder.cjs` must move together
when tests are added/removed.

## 6. IPC catalog regeneration (when commands change)

A temp-dir generator (`gen_ipc_docs.cjs`, recreated per need — not in
repo) rewrites the catalog section of `docs/IPC.md` and the README
command catalog from `src-tauri/src/commands/**` signatures, and a
checker verifies registered == documented == README-listed. The
generator embeds the grouped command list and a total-count assertion;
update both when commands are added/removed. Current surface: 82.

## 7. Known residuals / blockers (honest list)

Code-level, deliberately not yet solved:

- Tier 4 pattern matching cannot stop fully dynamic command construction
  (variables assembled at runtime). Compensating control: the Tier 3
  approval dialog shows the literal command text.
- Model downloads: SHA-256 TOFU pinning (first download trusted via
  HTTPS + size cap; catalog carries no hashes to pin against).
- Voice wakeword/AEC modules are unwired dead code; whisper feature path
  is cfg-gated and not compiled in default/CI builds.
- Context `workspace` means Dex's launch workspace, not the foreground
  app's project (documented in `context/collector.rs`).

User-action blockers (unchanged for many rounds):

- Lift the no-launch ban → updater E2E install/relaunch, release-build
  verification, 12 h soak re-run.
- SignPath: GitHub OAuth approval, then `SIGNPATH_API_TOKEN` secret +
  org/project/policy slugs; or Azure Artifact Signing subscription
  (no `az` CLI on this box).
- Clean-VM acceptance matrix (`docs/PRODUCTION.md` §2) needs elevation.
- Encrypted backup `C:\Users\Lakshya\Dex-Release-Backup\encrypted\dex-keys-2026-12-11.tar.enc`
  still needs an off-machine copy + password-manager storage.
- Worktree `D:\DexUpdaterTest` (branch `updater-e2e-test`) still exists —
  delete after updater E2E.

## 8. Environment pitfalls

- **Shared `CARGO_TARGET_DIR` hazard**: `src-tauri\target\release\dex.exe`
  may be the updater TEST binary (0.2.9, `com.dex.updater-test`) from the
  `D:\DexUpdaterTest` worktree — never publish/copy it. The real binary
  is repo-root `D:\Vault\Dex\dex.exe` (gitignored).
- `cargo test` on this box needs `--jobs 2` (pagefile pressure, os 1455).
- One integration test (`test_browser_dom_inspect_and_actuate_tools`)
  launches a real browser via the CDP ensure path; under full-suite
  parallelism it can flake on cold-start timing. Scroll now falls back
  to the native bridge on CDP failure and the ensure budget is ~10 s.
- The test-event HTTP helper (`utils::spawn_test_http_server`) forces
  `Connection: close` to avoid pooled-socket reuse flakes.
- Bash tool here is PowerShell: `$LASTEXITCODE` after pipelines reflects
  the last native command; `Select-String` contexts are the reliable way
  to surface cargo errors.
- Frontend tests live in `scripts/frontend.test.mts` (22 units, node's
  test runner via `npm test`); store-level tests exist for execution
  load/clear, history utils, payload utils, autonomy ceiling options.

## 9. Recent rounds (what the last audits changed)

1. Filesystem/bridge/frontend consistency: workspace-scoped enumeration,
   sensitive-path unification + resolved-path I/O, bridge framing/auth/
   deadlines, `dex_` redaction, attention wire shape, confirmed-value
   rollbacks, approval execution ids.
2. Autonomy parity: launch allowlist, primitive tier parity, verification
   oracle closure, loopback-fetch tier, delimiter secret scan + `.env`
   denylist, read redaction; frontend SomOverlay self-hide, loadExecution
   hijack, graph/chat binding.
3. Residual dispositions: two-phase self-engineer, Tier 4 normalization
   broadening, model SHA-256 TOFU, dead IPC removal (95→82), handle-
   verified file I/O, fabricated-telemetry removal.
4. Deep dive: agents tailer/resolver/monitor truthfulness, onboarding
   split-brain atomicity, context cache/consent, atomic timeline +
   dedup cumulatives, pet drag join/final-save, `panic="unwind"`,
   voice capture peek-drain/caps, cancel ownership + checkpoints,
   foreground-bound injection, clipboard-format guard, formatter
   preservation, ASR cancel propagation, TTS generation guard, planner
   offline patterns, updater/graph/store frontend races.

Each round ended: clippy 0, full tests green, secrets clean, commits
pushed, CI (`Windows Verification CI`) success on the tip.
