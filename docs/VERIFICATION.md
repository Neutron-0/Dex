# Verification — how we know everything works (and what still needs ears/eyes)

Three layers, in increasing order of realism. A feature is only called
**working** when it passes the highest layer that can reach it.

## Layer 1 — Automated gate: `npm run verify`

PowerShell wrapper (`scripts/verify.ps1`) running, in order:

1. Secret scan (`scripts/check-secrets.ps1`) — fails on leaked keys.
2. `tsc && vite build` — type-check + production frontend build.
3. Frontend unit tests (`scripts/frontend.test.mts`, node:test via esbuild):
   provider presets, IPC bridge mocks, privacy/execution/pet/voice stores
   (incl. visual-only `actionStatus`), pet boot-surface gate + dismissal +
   index.html invariants, Cyber Cat state mapping, GIF coverage/delay
   regression tests, speech-text preparation + status-narration guard.
4. `cargo clippy --all-targets -- -D warnings`.
5. Rust unit tests + **all integration suites** (`--tests`): agent loop,
   browser bridge (real Chrome via CDP), computer-use e2e scenarios,
   conpty terminal, context engine, developer tools, engine, Laya (incl.
   mock-server protocol + cooldown tests), model manager, pet-window
   geometry, privacy gate/redaction, proactive, security regressions,
   skills, smart dictation, storage (SQLite), UIA/SoM, VLM perception
   (mocked), voice pipeline/router/VAD, wakeword/AEC.

Notes:
- Exit code is authoritative: the script `exit 0`s only after every stage
  passes. Browser-bridge tests leave a headless Chrome grandchild holding
  the stdout pipe — if your shell seems to hang *after* `[OK]`, check the
  exit code / log file rather than the pipe.
- On this machine (15 GB RAM) run with `$env:CARGO_BUILD_JOBS=2` to avoid
  clippy OOM. A 101 exit from cargo usually means a real test failure —
  read the `FAILED` lines; never relax assertions to get green.

Latest full run: **exit 0** (secret scan OK, build OK, frontend 22/22,
clippy clean, Rust lib unit 164/164 + all 24 integration suites green —
303 passed, 1 ignored in total).

## Layer 2 — Live smoke tour: `scripts/smoke_cdp.mjs`

Real running app (root `dex.exe`), driven over WebView2 CDP:

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9222'
.\dex.exe            # root portable exe (keep the 4 runtime DLLs beside it)
# in another shell:
node scripts/smoke_cdp.mjs
```

52 checks: settings load + provider validation (live Groq catalog) +
live inference (`test_model_connection`), settings save roundtrip (DPAPI),
**all 19 Cyber Cat clips played on the pet via the bottom-bar picker** and
verified by resulting `src`, TTS engine status + Piper speak/stop accepted,
voice start→listening→stop state machine, system stats, window list,
privacy policy/flags/egress validation, timeline, onboarding, environment
report, preflight report (`run_preflight`: RAM/disk/WebView2/mic/display/log
checks) and log directory, context snapshot, skills list (122), local models,
language profile, execution history, dictionary add/remove, a **real LLM
execution to completion**, pet hide/show cycle. The script opens the dashboard
with `show_main_window` first, which also proves lazy window creation works.

Latest run: **52/52 passed** on the release build (includes `run_preflight`
and `get_log_directory` probes; single-instance also verified).

## Layer 3 — Manual checklist (hardware-in-the-loop)

Automation cannot hear or feel these. ~10 minutes:

- [ ] **Heard voice:** Settings → Voice → audition each engine (Piper local /
  Edge Neural / Windows). Confirm the *selected* engine is what plays, and
  the response voice sounds right to you.
- [ ] **Real speech in:** press F9 / click pet, say something, confirm the
  transcript is accurate (Whisper path) and only the *response* is spoken
  (no "Processing…" narration).
- [ ] **Dictation out:** dictate into Notepad — text lands formatted
  (fillers removed, punctuation, your dictionary terms).
- [ ] **Wake word / barge-in:** speak over the assistant mid-response — it
  stops and listens.
- [ ] **Pet feel:** drag around (smooth, clip ends on release), drop near
  edges (snap), leave 30s (sleeps on taskbar), poke 3× (annoyed), hover →
  Cat button → play every clip from the picker.
- [ ] **Provider flow:** paste a *fresh* Groq key → auto-validate shows
  Authenticated + catalogue; assign roles; restart app; assignments persist.
- [ ] **Computer use:** ask it to open an app / click something visible
  (approval prompts appear for risky steps).

## Feature matrix (current evidence)

| Area | Automated | Live smoke | Manual left |
|---|---|---|---|
| Provider validate/discover/roles | unit+integration | ✅ live (11 models, inference pong) | fresh-key paste flow |
| LLM chat/tool planning | integration (mocked LLM) | ✅ real execution completes | long multi-step tasks |
| Streaming responses | — | — | **not implemented** (non-streaming client by design) |
| Cyber Cat 19 clips | unit (mapping/coverage/delays) | ✅ picker plays all 19 on pet | feel/smoothness judgement |
| Edge physics (peek/snap/sleep-dock) | — | ✅ measured rects/transforms | visual polish |
| TTS (Piper/Edge/SAPI) | unit (prep/guard) | ✅ piper speak accepted | **audible quality** |
| ASR (Whisper/Vosk) | integration | ✅ state machine | **transcription accuracy** |
| Voice router/barge-in | integration | ✅ start/stop | wake word, interruption |
| Smart dictation | integration | profile/dictionary ✅ | text insertion into apps |
| Computer use (UIA/SoM/VLM) | integration (fixtures/mocks) | partial (status flows) | real desktop tasks end-to-end |
| Browser bridge | integration (real Chrome CDP) | — | real browsing session |
| Skills | integration | ✅ list/read (122 skills) | execute a harmless skill |
| Memory/storage (SQLite) | integration | ✅ via settings/history | long-term recall quality |
| Privacy gate/egress/redaction | integration + security suites | ✅ live probes | — |
| Laya | unit (mock server + cooldown) | ✅ fallback decisions live | real Laya server on :8000 (optional) |
| Pet window lifecycle | integration (pet_window_tests) | ✅ hide/show, drag, dock | multi-monitor unplug scenarios |
| Onboarding | integration | ✅ status read | full wizard walkthrough |

Honest gaps: streaming is absent by design; vision live depends on a
vision-capable model being assigned (current Groq catalogue for this
account has none suitable — role stays unassigned rather than guessing);
`score_tool_risk` (Laya) is not yet wired into any gate.
