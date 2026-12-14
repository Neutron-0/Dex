# Project Dex — Engineering Overhaul & Audit Summary

## Overview

This document records the engineering overhaul performed on the `overhaul/engineering-modernization` branch, covering architectural restructuring, security/privacy hardening, crash/panic fixes, performance improvements, and the unified verification harness.

## Key Findings & Fixes

### 1. Security & Privacy Boundaries (P0)
- **Silent Privacy Policy Override (`runtime.rs`, `planner.rs`)**: Both `ExecutionRuntime::run_execution` and `Planner::create_plan` previously instantiated `PrivacyGate::new()` and silently overwrote `local_only_mode = false` and `allow_cloud_egress = true` whenever a cloud API key was configured. Replaced with a shared, read-only `LlmClient::can_dispatch(PrivacyGate::shared())` check that never mutates user privacy policy.
- **Cloud ASR Privacy Bypass (`voice/asr/multi.rs`)**: `MultiAsrEngine::transcribe` dispatched microphone audio to Groq/OpenAI Whisper without checking `PrivacyGate`. Now enforces `!policy.local_only_mode && policy.allow_cloud_egress` before any cloud ASR call, falling back to local Vosk when local-only mode is active.
- **Egress Localhost URL Bypass (`privacy/egress.rs`, `utils.rs`)**: Replaced substring checks (`destination.contains("localhost")`) with strict URL authority/host parsing (`crate::utils::is_local_url`), blocking bypasses such as `https://localhost.evil.com` or `https://evil.com/?q=127.0.0.1`.
- **Self-Engineering Repair Safety Bypass (`skills/mod.rs`)**: `self_engineer_and_test` now runs `validate_script_safety` on both the initial generated script and any LLM-repaired script before execution.
- **Local Bridge Server Hardening (`native/local_bridge.rs`)**: Added a 10-second socket read timeout and explicit `413 Payload Too Large` response for requests exceeding 512 KB.

### 2. Crash & Panic Prevention (P0)
- **UTF-8 Byte-Slice Panics (`utils.rs`, `tools/files.rs`, `tools/terminal.rs`, `engine/agent_loop.rs`, `native/web.rs`)**: Replaced unsafe fixed-offset slicing (`&s[..N]`) with `crate::utils::truncate_str(s, max_bytes)` using `is_char_boundary`.
- **Unicode Case-Folding Panic (`privacy/redaction.rs`)**: Replaced `input.to_lowercase().find("bearer ")` + `&input[pos + 7..]` with token-based ASCII case-insensitive scanning, and expanded detection/redaction to cover `gsk_`, `AIza`, `AKIA`, `nvapi-`, `gho_`, and `xox[baprs]-` tokens.

### 3. Reliability, Test Isolation & Modularity (P1–P2)
- **False-Positive Laya Health Check (`engine/laya.rs`, `commands/settings.rs`)**: Added `LayaEngine::ping()` to probe the remote HTTP endpoint directly without falling back to local heuristics, fixing `test_laya_connection`.
- **Test Isolation (`engine/runtime.rs`, `tests/engine_tests.rs`, `privacy/gate.rs`, `personalization/manager.rs`)**: Added `ExecutionRuntime::new_offline_in_memory()` so `engine_tests` are deterministic regardless of host-machine API keys; removed stray `privacy_test.json` / `personalization_test.json` workspace writes from test constructors.
- **Resource Pooling (`storage/db.rs`, `utils.rs`, `privacy/gate.rs`, `native/memory.rs`, `state/settings.rs`)**: Added `Database::shared()`, `PrivacyGate::shared()`, and `utils::shared_http_client()` to eliminate repeated SQLite connection/schema initialization and HTTP client construction per request.
- **Frontend Modularization (`src/features/settings/`)**: Split the 921-line `SettingsView.tsx` into `providerPresets.ts`, `PrivacySettingsSection.tsx`, `VoiceSettingsSection.tsx`, `ProviderSettingsSection.tsx`, and `LayaSettingsSection.tsx`.
- **Static Analysis**: Resolved all `cargo clippy --all-targets` warnings.

## Verification Workflow

Run the complete native Windows verification suite with:

```powershell
npm run verify
```

Or run individual checks:
- `npm run check:secrets` — Secret pattern scan across tracked/staged files
- `npm run build` — TypeScript type-checking (`tsc`) and Vite production bundle
- `npm test` — Node.js native TypeScript unit tests (`scripts/frontend.test.mts`)
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
- `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 2`
- `cargo test --manifest-path src-tauri/Cargo.toml --tests -j 1` (sequential link to stay within Windows virtual memory limits)

---

## Hardening Round — Filesystem, Bridge & Frontend Consistency

A follow-up audit round (code-reading only, no GUI verification) closed the
remaining logical gaps.

### Filesystem & Autonomy (`native/files.rs`, `computer_use/autonomy.rs`, `tools/files.rs`, `tools/code.rs`)
- **Unapproved metadata exfiltration**: `list_directory`, `search_files` and
  `git_status` were Tier 0 everywhere. They are now Tier 0 only inside the
  authorized workspace (the process CWD) and Tier 3 (approval required)
  outside it — the same effect-based rule that already governed file reads.
- **Unbounded enumeration**: directory listing is capped at 2 000 entries
  (50 000 scanned) and file search at 20 000 canonicalized directories.
  Search roots are canonicalized before walking, so a symlink or junction
  cannot escape the workspace.
- **Sensitive-path aliases**: one `path_is_blocked` policy now guards reads,
  writes, code edits and patch application. It rejects trailing dot/space
  aliases, NTFS alternate data streams (`file.txt:stream`, `::$DATA`) and
  the bridge token files — including after canonicalization, and reads/writes
  operate on the resolved path.
- **Secret redaction**: `SecretRedactor::is_secret_token` now also detects Dex
  bridge tokens (`dex_` + 32 hex characters).

### Local Bridge (`native/local_bridge.rs`)
- Strict HTTP framing: duplicate `Content-Length`, non-numeric lengths,
  `Transfer-Encoding` and truncated bodies are refused before routing.
- Authentication is evaluated **per request** (not per connection snapshot),
  with a 3 s header deadline and a 10 s body deadline, so an unauthenticated
  slow-loris cannot hold a connection permit.
- Responses are bounded (16 MB) and writes have a 15 s deadline; screenshot
  captures run on `spawn_blocking` with a concurrency limit of 2 and a 4M
  pixel cap; dry runs are capped at 4 concurrent executions.
- `/api/goal` validates its input (`400`/`413`) and never echoes another
  run's goal in a `409`.
- Token generation/revocation hold the store write lock across the disk and
  memory updates; a failed delete empties the token file so it cannot be
  reused instead of silently reporting success.

### Frontend consistency (`src/`)
- **Attention wire format**: `AttentionDecision` is now internally tagged
  (`{"type": "PetReaction", ...}`), matching the TypeScript union; the
  browser mocks were rebuilt from the Rust contracts (agent sessions,
  installations, context snapshot, attention diagnostics, voice state).
- **Store correctness**: optimistic updates now roll back to the last
  *confirmed* backend value (not a pre-update snapshot), failed authoritative
  loads are never written back as defaults, and per-operation sequencing
  prevents a stale response from repopulating a banner (provider validation
  and connection testing use independent sequences).
- **Approvals**: the approval dialog carries the execution id, so an answer
  is always delivered to the run that asked for it; a history entry can no
  longer hijack a live run.
- **Error surfacing**: failed saves, refused policy writes, failed execution
  controls, stale system-health reports, agent-installation failures and
  silent TTS previews are now visible instead of being swallowed.
- **TTS**: `ttsService.speak` returns whether speech was actually produced,
  so the voice audition no longer claims success on silence; status narration
  is still never spoken.
- **Resource hygiene**: the SOM overlay no longer accumulates expired timer
  handles, and the inspector discards payload responses for a step that is
  no longer selected.

## Hardening Round — Autonomy Parity, Verification Oracle & State Races

Another code-reading audit round (Rust backend, frontend, IPC contracts in
parallel). IPC verdict: no runtime-breaking drift (95 commands match);
closed the remaining browser-mock gaps (`start_execution_dry_run`,
`pause_execution`, `resume_execution`) and the `DevCaseMode`/`DictationMode`
union gaps (`auto`, `continuous`).

### Autonomy parity (`computer_use/autonomy.rs`, `native/win32.rs`)
- **App launch is allowlist-based**: only the friendly aliases the launcher
  maps are Tier 1. Any explicit path/protocol, quoted or trailing-dot form,
  executable extension (`.exe/.bat/.ps1/.lnk/...`), or unlisted program is
  Tier 3 — the old finite dangerous-name list missed `regsvr32`, `msbuild`,
  `evil.exe`, `powershell.` and more. The same rule applies to `launch_app`,
  the `computer_use` `open_app` primitive, the local bridge `/api/app`
  endpoint (friendly aliases only; the bridge has no approval UI), and
  voice "open X" (non-aliases refused by voice).
- **Primitive parity**: `drag_drop`, `select_text`, `copy_selection` and
  `resize_move_window` via `computer_use` are Tier 3, matching the
  standalone tools; `voice_text_edit` delete operations are Tier 3.
- **Verification oracle closed**: `VerificationSpec::FileExists` now obeys
  the same policy as `read_file` — protected paths and anything outside
  the authorized workspace are refused instead of returning a
  1-bit-per-call content oracle.
- **Loopback fetch is Tier 3**: `fetch_url` to loopback/private/link-local
  hosts or `.local/.lan/.internal` names requires approval; public URLs
  stay Tier 0 observation.
- **Tier 4 patterns** are matched after stripping quotes/backticks and
  collapsing whitespace, with token-boundary checks for short verbs (so
  `Remove-Item "C:\x" -Force -Recurse` matches while benign JS
  `model / scale` does not).

### Secrets & sensitive paths (`privacy/redaction.rs`, `native/files.rs`)
- The secret scanner now finds delimiter-embedded credentials
  (`{"api_key":"sk-..."}`, `API_KEY=...`, URL passwords, inline `Bearer`
  values) at the egress boundary, and `read_file` output is redacted
  before it reaches any observation surface.
- The sensitive-path denylist covers `.env` files (templates stay
  readable), browser secret stores (`Local State`, `Web Data`), and any
  `*.token` credential file.

### Execution honesty (`tools/*`, `engine/*`, `models/*`, `native/*`)
- Non-zero terminal exits fail the step (output included in the error);
  invalid `cwd`/`repo_path` arguments are rejected instead of silently
  running in the process directory; planned runs that stop at the step cap
  with steps still pending, and agent-loop runs that exhaust turns without
  a final answer, finalize as failed — not completed.
- `SendInput` insertion counts, foreground-focus verification and
  `PostMessageW` results are propagated instead of assumed.
- Model downloads extract into a staging directory and swap into place
  (with backup-restore on failure) so a failed re-download cannot destroy
  the working model; provider/Whisper response bodies are read with hard
  byte caps; the shared HTTP client refuses redirects into local/private
  hosts.
- Skills run through one shared `SkillManager` (no per-call catalog copies
  that could lost-update each other's manifests); execution stats persist
  best-effort so a manifest failure cannot turn a completed run into a
  retry-inducing error; approval dialogs for `execute_skill` now show the
  script path, fingerprint and a redacted excerpt of the code being
  approved.
- Log files rotate mid-run at the 5 MB cap (previously only at startup),
  log lines are secret-redacted before persisting, and crash reports are
  pruned to the newest 20.
- Wipes are refused while an execution is live (a live run would re-save
  its history on finalize), and the DB checkpoints/vacuums after a wipe.

### Frontend races (`src/`)
- The main window no longer mounts the SOM overlay: it rendered
  screen-space badges inside the dashboard and its window-sync hid the
  main window itself on mount. Overlay sync is guarded to the overlay
  window label, and badge expiry uses a single superseding timer.
- `loadExecution` is sequence-guarded (post-await hijack re-checked),
  fails loudly for missing records instead of navigating History to a
  stale graph, and rebuilds the approval dialog when loading a
  `waiting_approval` run. A reply arriving after `ExecutionStarted` no
  longer orphans the run as "failed" — it reconciles against the backend.
- Chat projections: completion/failure no longer overwrite approval-audit
  messages, cancelled/paused/resumed runs project correctly, and the graph
  is bound to its execution id (foreign-run events dropped).
- Personalization edits are refused until the backend profile has loaded
  (defaults can no longer be written over stored mappings); store
  fetch/confirm sequencing was aligned across privacy, voice, attention,
  models and skills stores; the timeline can no longer resurrect cleared
  items through the snapshot merge or survive a data wipe.
- Provider test/validation results are invalidated by credential, model
  and endpoint edits and by external provider replacement; the voice
  audition speaks through the exact selected engine (no silent cloud
  substitution for an explicit local choice); onboarding load/test races
  and pre-load-editable settings sections (now inert until loaded) were
  closed; dry-run history entries rerun as dry runs.
- Accessibility: approval dialog semantics + safe-default focus, real
  buttons/radio semantics for step cards, skill filters, onboarding
  providers and voice cards, `aria-label`s on icon controls, and input
  length bounds matching the backend caps.

## Residual Disposition Round

The prior round's known residuals were fixed or formally dispositioned:

- **Self-engineered code no longer test-executes unseen.** Self-engineering
  is now phase 1 only: generate, safety-validate, register. Execution is a
  separate approval-gated `execute_skill` step whose dialog previews the
  script (path, fingerprint, excerpt). Voice self-engineering likewise
  registers without running.
- **Tier 4 evasion surface reduced, not eliminated.** Matching now also
  normalizes subexpression/grouping punctuation and `${IFS}` whitespace
  idioms. Fully dynamic construction (variables assembled at runtime)
  cannot be pattern-matched; the compensating control is that the literal
  command text is what the Tier 3 approval dialog shows the user.
- **Model downloads are checksum-pinned (TOFU).** The catalog carries no
  hashes, so the first successful download's SHA-256 is pinned in the DB
  and every later download must reproduce it or installation is refused
  before extraction/swap. First-download trust rests on HTTPS + size cap.
- **Dead IPC surface removed.** 13 registered commands with no frontend
  caller (window toggles, continuous-listening forms, signal/egress
  probes, `get_skill`, `get_model_status`, `evaluate_laya_decision`,
  pet-position save) were unregistered along with their wrappers and
  browser mocks: 95 -> 82 commands. Native implementations used by the
  tray/pet subsystems are unchanged.
- **Path TOCTOU closed for file I/O.** `read_file`/`write_file`/
  `code_edit`/`apply_patch` now open through a handle and verify the
  handle's final path against the policy-checked resolved path before
  reading or writing a byte; a swapped symlink/junction is refused.
  Residual same-user risk is limited to directory-level races during
  parent creation, which cannot redirect the verified file itself.
- **Fabricated telemetry removed.** CPU temperature reports `null` when
  no sensor exists (no utilization-derived estimate presented as
  measured), unknown processes report `unknown` (not `explorer.exe`),
  and the VLM summary uses the real foreground window title.

## Deep-Dive Round — Agents, Voice Internals, Remaining Frontend

A further parallel audit covered the subsystems the earlier rounds had
only skimmed (external-agent adapters/monitor, onboarding diagnostics,
context collector, activity timeline/dedup, pet window + tray, voice
capture/ASR/formatter/router/TTS, remaining frontend stores and the
updater flow). Notable closures:

- **Agent awareness truthfulness**: the log tailer holds partial lines
  across polls/chunk boundaries and advances only by bytes consumed;
  adapters re-resolve their log target each poll (session rotation),
  drain exit backlogs before returning, dedupe marker kinds per poll,
  and Claude no longer scans `history.jsonl` prompt text for state
  keywords (nor matches any process whose cmdline merely mentions
  claude). The resolver is recency-first (newest marker wins ties by
  batch order) and process-only presence resolves to Idle, not Working;
  the monitor retains evidence until expiry, updates sessions every
  poll, and emits on entering Completed/Waiting/Failed/Idle-from-Working.
  Installation detection no longer treats a config directory as proof
  of install.
- **Onboarding/diagnostics honesty**: STT capability requires a real
  per-provider key plus egress permission; provider health uses
  per-provider keys (case-insensitive); Ollama health is probed;
  hotkey registration outcome is recorded from the real registration
  results; unknown free-disk is a warning; persistence is atomic
  (temp+rename) with rollback across the DB/file pair under an op lock,
  corrupt DB rows fall through to the file, and poisoned locks recover.
- **Context**: snapshots are stamped after collection, future timestamps
  are stale (never fresh-forever), cache hits re-check current privacy
  consent before serving, collection is single-flight, process names use
  a direct WinAPI query, and git worktrees/submodules/detached HEAD
  resolve correctly. Workspace semantics are documented as Dex's launch
  workspace, not the foreground app's project.
- **Activity**: timeline load is size-capped, saves are atomic with
  counters reset only after success, poisoned locks recover everywhere,
  clears propagate failures, and the deduplicator reports cumulative
  occurrence totals with a collision-safe key and bounded entries.
- **Pet/windows**: dashboard creation is serialized and built hidden so
  the first toggle press shows instead of create-then-hide; visibility
  results are verified; the drag thread is joinable, revalidates its
  HWND and mouse button, and saves the final position on every exit
  path; reclamp persists only after a successful move. Release builds
  use `panic = "unwind"` so the runtime/watchdog panic supervision
  actually functions in release (it was inert under `panic = "abort"`).
- **Voice**: toggle capture no longer replays the whole recording to the
  silence detector every poll (peek semantics) and recordings hard-cap
  at 10 minutes with auto-finalize in every mode; cancel during
  processing only signals (the in-flight context unwinds and cancels
  any started execution) instead of resetting state out from under it;
  processing panics are recovered with an ownership-checked reset;
  dictation injection is bound to the session-start foreground window;
  paste injection refuses non-text clipboards and propagates restore
  failures; scratch/undo/clear verify their keystrokes (clear-all is
  really Ctrl+A+Delete now, trailing "scratch that" discards only the
  current utterance); the formatter preserves paragraph breaks,
  dedupes punctuation, skips decimals/abbreviations when capitalizing,
  and dev-case no longer skips the dictionary; Laya volume/media routing
  uses canonical tool actions with unmute checked before mute, real
  server confidences only in confirmation text, and per-endpoint
  cooldowns; ASR cancel reaches cloud engines (shared flag, plaintext
  HTTP refused for remote endpoints), Vosk decodes in cancel-checked
  chunks with honest metadata, multi-engine re-probes downloaded models
  and logs cloud fallthroughs with causes retained; TTS speaks are
  serialized with a generation guard so barge-in cannot resurrect
  synthesis; the hardware tool honors volume `value` presses and
  verifies SendInput.
- **Frontend**: timeline loading clears on invalidation; graph tool/step
  completion merges payload fields without nulling them and parked or
  paused steps stop spinning; updater install/relaunch failures are
  distinguished (an installed update is never reported as an install
  failure or offered for reinstall) with a synchronous double-click
  guard; agent/proactive stores keep per-action errors and sequence
  pet-state against push events; widget bubbles clear on
  failed/cancelled runs; the pet boot stand-in dismisses on image error
  or timeout; graph refits per execution; layout subscribes per-field
  and whitelists tab navigation payloads.
