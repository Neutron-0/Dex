# Scalability, Low-End Devices & Production Readiness

Honest engineering assessment of Dex as of v0.3.0. Numbers are measured on
the reference machine (Windows 11, 1920x1080, 15 GB RAM) with
`npm run bench`; re-run it on target hardware instead of trusting this page.

## Verdict in one table

| Question | Answer | Why |
|---|---|---|
| Scalable? | **Yes for its product shape, no as a server** | Single-user desktop agent. Scales across providers, models, tools and skills; scales over time via SQLite. Not multi-user/multi-tenant by design. |
| Low-end friendly? | **Acceptable on 8 GB, marginal on 4 GB** | WebView2 baseline dominates. Measured ~0.5 GB total after idle-memory work; would have been ~1 GB before. |
| Production ready? | **Feature-complete, not distribution-complete** | Functionality verified end-to-end; auto-update, crash/log telemetry, and installer validation are implemented — CA signing (SignPath/Azure) and the clean-VM acceptance run remain. See `docs/PRODUCTION.md`. |
| Delivers value? | **Yes, in a specific niche** | Local-first ambient assistant with visible execution, 122 skills, offline ASR, computer use, privacy gate. |

## What "scale" means for this app

Dex is not a web service. The meaningful axes:

1. **Providers and models** — unbounded. Catalogues are discovered live per
   provider (11 models returned by Groq during smoke), roles are assignable,
   keys are per provider. Adding a vendor is configuration, not a rebuild.
2. **Tools and skills** — 122 skills are read from disk at runtime; adding a
   skill is dropping a manifest, no recompile.
3. **Data over time** — SQLite WAL. `execution_history` is now indexed and
   capped at the newest 1000 rows; the in-memory timeline is capped at 500
   and the UI keeps 200. Previously history grew forever.
4. **Concurrent work** — Tokio multi-threaded runtime; executions are
   single-goal workflows, not fan-out jobs. This is intentional: a desktop
   assistant should not saturate the machine it assists.
5. **Multi-user / multi-device** — not supported and not planned in this
   architecture. No accounts, sync, or server component.

**Conclusion:** it scales the way a power-user desktop tool should, and
does not pretend to be SaaS.

## Measured footprint

Command: `npm run bench` (launches root `dex.exe`, samples 10 s idle).

| Metric | Before | After this pass |
|---|---|---|
| Binary on disk (root exe) | 39.8 MB (debug) | **18.4 MB (release, updater plugin included)** |
| Cold start to first window | 2.5–3.3 s | **0.8 s warm cache / 3.9–5.3 s cold** |
| Idle CPU (one core) | 0.23 % | 0.27 % (no regression) |
| `dex.exe` working set | 179 MB | **51 MB** |
| `dex.exe` private commit | ~660 MB | **21 MB** |
| WebView2 processes (owned) | 8, 788 MB (3 windows loaded) | **7, ~480 MB (dashboard not loaded; system-wide counts vary 480–760 MB with other apps' WebView2 processes present)** |
| Approx total working set | ~970 MB | **~530 MB** |
| Dashboard memory | paid at all times | **~300 MB only while open** |

The dominant win: the Vosk acoustic model used to load eagerly during
startup. It is now loaded on first transcription. That alone removed
~600 MB of commit and moved model failure from "app won't start" to
"transcription reports the model problem".

Second win: the dashboard React renderer (graph, settings, chat) used to be
created hidden at every launch. It is now created on first use — tray,
Ctrl+Shift+D, the widget button, or onboarding. On an 8 GB laptop that is the
difference between a comfortable idle footprint and a tight one.

## What was changed in this pass

1. **Lazy offline ASR** (`voice/asr/vosk.rs`, `multi.rs`) — model loads on
   first `warmup`/`transcribe`, path probing cached once instead of per
   utterance.
2. **Adaptive voice ticker** (`lib.rs`) — 40 ms polling only while a session
   is actually listening; 500 ms otherwise.
3. **Single instance** (`tauri-plugin-single-instance`) — a second launch
   focuses the running app instead of spawning a duplicate pet, tray icon and
   hotkey set.
4. **Database retention + indexes** (`storage/db.rs`) — time-ordered indexes
   for history reads; newest-1000-row cap enforced at startup.
5. **Content-Security-Policy** (`tauri.conf.json`) — was `null`; now a
   self-only script policy, explicit connect/img/font allowances, and the
   inline boot script moved to `public/boot.js`.
6. **Lazy dashboard window** (`native/app_windows.rs`) — created on first
   use instead of hidden at startup (~300 MB saved at idle).
7. **Runtime benchmark** (`scripts/bench_runtime.ps1`, `npm run bench`) — so
   these claims stay reproducible.

## Known limits (by design or deferred)

| Limit | Impact | Mitigation / next step |
|---|---|---|
| WebView2 runtime required | Windows 10/11 only, ~300–400 MB baseline | Accepted; could offer a Tauri "webview fixed version" bundle |
| Resident windows at startup (`widget` + hidden `main` dashboard shell; `overlay` created on demand) | Widget and overlay renderers cost ~40–90 MB each when live | Dashboard window contents are lazy-created on first show; overlay could be created on first computer-use action (est. −60–90 MB idle) |
| GIF clips | ~5 MB assets, one decodes at a time | Fine; avoid preloading all 19 if memory-critical |
| Dashboard-show CPU burst | Showing the dashboard (tray/hotkey/second launch) can drive dex.exe to ~2 cores for the first minutes (WebView2 controller + renderer warmup; one thread measured 315 CPU-seconds over 13 h ≈ 0.7% avg), then settles to ~0.1–0.3% idle | Acceptable warmup cost; steady-state idle unaffected. Tracked for a future wry/composition investigation |
| No response streaming | Long answers appear only when complete | Non-streaming client by design; streaming is the top UX gap |
| CA signing pending | Releases carry a self-signed test signature until SignPath/Azure activation (SmartScreen may warn); auto-update + crash reporting are implemented | See production checklist |
| Vision role unassigned | VLM features need a vision-capable model | Assign one when the account catalogue offers it |
| `panic = "abort"` in release | A panic terminates instead of unwinding | Deliberate size/speed trade-off; crash reporting would cover it |

## Production checklist

Done or verified:

- [x] Provider/model validation against the live catalogue, live inference
- [x] DPAPI-encrypted keys at rest, never logged
- [x] Local bridge authenticated with a per-install token
- [x] Capability allowlist is minimal (`shell:allow-open` only)
- [x] Privacy gate on cloud ASR / egress, redaction tests
- [x] Single-instance behavior
- [x] CSP (no inline scripts, self-only script origin)
- [x] Bounded history, indexed reads, WAL
- [x] Repeatable verification: unit/integration suites, live CDP smoke,
      runtime benchmark

Still required before calling it "shippable to strangers":

- [x] Code signing hook (Authenticode) — build fails loudly if a configured
      signature is invalid. **Certificate itself is an operator purchase.**
- [x] NSIS + MSI installers produced by `npm run release:installer`
- [ ] Clean-VM acceptance run with those installers (**operator: fresh VM**)
- [x] Auto-update channel with minisign verification
- [x] Rollback path (`scripts/rollback.ps1`, older installers kept locally)
- [x] Structured file logging with rotation (`%APPDATA%\Dex\logs`)
- [x] Crash reports with backtrace (`crash-<timestamp>.log`)
- [x] First-run hardware preflight (RAM, disk, WebView2, mic, displays, logs)
- [x] Multi-monitor / DPI resilience (clamping, scale-change, 5 s watchdog)
      with unit tests; physical matrix documented in `docs/PRODUCTION.md`
- [x] Soak harness (`scripts/soak.ps1`); clean 30-min and 1-h completions,
      ~13 h continuous uptime observed (pid constant, handles flat). The
      formal 12-h scheduled run aborted at 88 min (dex exited twice without
      a crash log; the sampler's single-shot restart then gave up — sampler
      now retries restarts 5× and resets its CPU baseline on pid change).
      A fresh 12-h run on the release build remains the operator gate
      (Task Scheduler `DexSoak12h`, CSVs in `release-output/soak/`)
- [x] Data export/delete path (Settings → System Health → Your data)

See [PRODUCTION.md](PRODUCTION.md) for the runbook behind each item.

## Value proposition

Strongest differentiators, all implemented and testable:

- **Visible execution** — the graph is the product; users see plan, steps,
  approvals, recovery instead of a spinner.
- **Local-first voice** — offline Vosk plus cloud Whisper fallback, with a
  privacy gate deciding whether audio may leave the machine.
- **Real desktop control** — UIA + Set-of-Marks + computer-use tools, not a
  chat window pretending to act.
- **Extensible skills** — 122 skills on disk, no rebuild to add one.
- **Personality** — 19 hand-authored Cyber Cat clips wired to real state.

Weakest points to fix before a public launch: no response streaming, no
vision model assigned, and a Windows-only footprint.

## How to re-measure

```powershell
npm run bench                 # start, idle CPU, memory, webview footprint
npm run verify                # type-check, unit + integration, clippy
# live tour (see docs/VERIFICATION.md):
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9222'
.\dex.exe
node scripts/smoke_cdp.mjs
```
