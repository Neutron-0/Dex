# Dex Feature Audit — Next-Generation Overhaul (2026-12-09)

Independent audit of the implementation as found, with evidence. Statuses:
**Verified** (executed against real behavior), **Fixed+Verified**, **Partial**,
**Blocked** (external dependency), **Not tested**.

## A. AI providers & models

Root cause of "API keys don't validate" (two compounding defects):

1. Stored settings had provider=`grok` (xAI, api.x.ai) with a Groq `gsk_` key
   and model `grok-2` on top. Every request went to xAI with a Groq key → 401.
   The old discovery also filtered out non-chat models entirely, so Whisper
   could never appear/select.
2. The stored Groq key itself is rejected by Groq (`401 Invalid API Key`,
   verified live 2026-12-09, 56-char shape, no internal whitespace). The user
   must paste a fresh key; the new validation UI now says exactly that.

| Feature | Status | Evidence |
|---|---|---|
| Authenticated model discovery (`GET {base}/models`) | Fixed+Verified | `validate_provider`; live NVIDIA probe: HTTP 200, 33 models, 212 ms. Unit tests parse fixtures. |
| Typed validation states (not_configured/invalid_key/permission_denied/rate_limited/network_unavailable/provider_unavailable/privacy_blocked) | Fixed+Verified | `ProviderValidationStatus`; Groq 401 classified `invalid_key` live. |
| Full catalogue preserved (STT/TTS/embeddings not filtered) | Fixed+Verified | `parse_models_response` keeps all; unit test asserts Whisper preserved and never classified chat. |
| Capability classification (chat/reasoning/tool/stt/tts/vision/embedding) | Fixed+Verified | Provider metadata (`capabilities`, `supported_endpoints`, `architecture.modality`) + verified Groq docs table by exact ID; unknown stays unknown. Unit tests. |
| Independent roles: primary, reasoning(script), fast, research, vision, STT(transcription), TTS(provider), embeddings | Fixed+Verified | Settings fields persisted per provider; UI selects from catalogue; ASR uses assigned STT model (`MultiAsrEngine`). |
| Preferred assignments (Llama 3.3 70B + Whisper Large V3) | Fixed+Verified | Applied only when catalogue confirms the ID and role is empty; never overwrites user selection or refresh. |
| No silent model substitution at runtime | Fixed+Verified | `clean_model_name_for_provider` only strips prefixes; selected ID sent verbatim; stale selection warned in UI. |
| Chat inference with selected model | Partial | Code path verified by unit/integration tests with mocks; live Groq inference blocked by invalid stored key. NVIDIA key works for discovery; chat completion not exercised live this session. |
| Streaming responses | Not tested | Client uses non-streaming completion; no streaming path exists to verify. |
| Groq-key-under-xAI migration | Fixed+Verified | `migrate_groq_key_stored_under_xai` + unit tests (provider/base/model rewritten, key preserved). |
| Credential storage | Fixed+Verified | DPAPI encryption at rest (`dpapi:v1:`) for top-level + per-provider keys on save; decrypt on load; legacy plaintext readable; roundtrip unit test on Windows. Keys still transit to the frontend settings field (existing architecture) and are never logged (`scrub_secret`). |

Degraded provider notes: Anthropic discovery now uses the real
`GET /v1/models` (x-api-key) instead of a hard-coded list. Groq `/models`
carries no capability fields, hence the verified-metadata table; unknown
Groq IDs remain "capability unknown" until Groq docs/metadata cover them.

## B. Cyber Cat desktop pet

| Feature | Status | Evidence |
|---|---|---|
| All 19 supplied GIFs used | Fixed+Verified | Copied to `src/assets/cybercat/` then recoloured (blue→orange accents only; frames/timings unchanged, ≥90ms delays test-enforced). Every filename imported (`ALL_CYBERCAT_ASSETS`) + test asserts all 19 present. Settings gallery renders all 19 clips with trigger labels (screenshot-verified). Full reference: `docs/CYBER_CAT.md`. |
| State mapping from real stores | Fixed+Verified | `resolveCyberCatState` maps every clip to a distinct reachable trigger (dragging/error/annoyed/approval/sweeping-after-cancel/building-on-replan/carrying-between-steps/conducting/planning tiers by step-count **and elapsed seconds**/listening/speaking/happy/sleeping-30s). Live CDP tour on the root exe observed all 14 full-size states in one session. Dwell-hold ≥1.2s for work phases; preloads prevent swap flicker. Deviation (documented): no talking clip exists — speaking reuses `happy` (theme's attention mapping). |
| Mini variant | Fixed+Verified | Sidebar cat always uses mini pack; desktop pet toolbar toggle. Live: mini-alert (approval), mini-happy (celebrating) seen in sidebar screenshots. |
| Boot surface (no blank transparent window) | Fixed+Verified | index.html paints Cyber Cat idle GIF (`public/dex-boot-cat.gif`) before bundle; `PetCanvas` dismisses on first loaded frame; gated to ≤480px widget viewport (or ?window=widget); absent on main/overlay. |
| Transparent compositing | Verified | GIFs have transparent bg (index 253); real-screen desktop captures show clean compositing. (CDP `captureScreenshot` shows a purple disc artifact from alpha handling — not user-visible on the real desktop.) |
| Click/drag/annoyed reactions | Fixed+Verified | Drag uses pointer capture + awaited native drag (clip ends on release via drag settle / document pointerup backup; no blur/buttons guards, which cut the clip short); 3 pokes in 2.5s → annoying 3.5s. Real-mouse drag test: clip sustained through move+hold, cleared on release, window follows. |
| Desktop visual check | Verified | Real-screen + CDP captures: idle cat, listening bell clip, settings provider page, gallery grid. |

## C. Voice

Pipeline traced: cpal capture → VAD → wake word → ASR (`MultiAsrEngine`:
cloud Whisper first when PrivacyGate permits, else local Vosk) → VoiceRouter →
response → TTS playback → barge-in stops TTS. Vosk is ASR only; it never
produced speech.

Robotic-voice root cause: in Tauri, `ttsService.speak` always called native
`say`-style Windows SAPI (David/Zira/Hazel via PowerShell System.Speech) and
only fell back to the natural Edge Neural voices on error. The browser path
used Edge; the desktop path — the one the user hears — never did.

| Feature | Status | Evidence |
|---|---|---|
| Piper local neural TTS | Fixed+Verified | Real install on this machine (official piper 2023.11.14-2 windows build + en_US-lessac-medium 63 MB). Synthesis of audition sentence: 1.46 s cold, 6.10 s audio, RMS 5439 vs SAPI 7.89 s/RMS 2692 (SAPI also generated a WAV for comparison). Playback via SoundPlayer, stoppable. |
| Kokoro-82M evaluation | Partial | Assessed: ONNX runtime + Misaki phonemizer + espeak-ng pipeline needed; larger integration than Piper for a marginal quality gain on this machine, and Piper ships a self-contained Windows binary. Not integrated; documented as future option. Windows 11 natural OneCore voices (Aria/Jenny/Guy) are NOT installed here (registry shows only legacy voices). |
| Edge Neural in Tauri | Fixed+Verified (code) | Engine `edge` now synthesizes in the WebView2 frontend in Tauri too, PrivacyGate-gated; falls back to local engines. |
| Engine selection + audition | Fixed+Verified (code) | Settings: Auto/Piper/Edge/Windows; audition sentence constant; preview uses the exact selected engine+voice via `ttsService.speak(text, voice, engine)`. |
| Speech rate control | Fixed+Verified (code) | Slider persists; applied to Edge SSML %, Piper --length-scale, SAPI rate, WebSpeech rate. |
| Only responses are spoken | Fixed+Verified | Progress narration ("Processing: …" from AssistantActionStarted) now goes to a visual-only `actionStatus` field and is never spoken; `ttsService.speak` additionally rejects status narration (`isStatusNarration`) without interrupting a playing response. Unit-tested at store + guard level. |
| Whisper STT model actually used | Fixed+Verified (code) | `MultiAsrEngine` builds Groq/OpenAI transcribers from the assigned transcription_model + provider base. Live transcription not exercised (Groq key invalid; no mic test in harness). |
| Wake word / VAD / dictation / barge-in | Partial | Existing tests pass (voice_tests, wakeword_aec_tests, smart_dictation_tests). Live mic end-to-end not re-run this session. |
| Local-only mode | Verified (code) | PrivacyGate blocks cloud ASR/TTS egress; Piper+SAPI+Vosk remain. `SettingsView.handleSave` auto-enables cloud egress when saving a non-empty key — pre-existing behavior flagged below. |

## D. Rest of application (existing suites re-run under `npm run verify`)

| Area | Status | Evidence |
|---|---|---|
| Frontend units | Verified | 22/22 (providers preset + provider-switch key flag, bridge mock incl. Rust-contract mocks, privacy/execution/pet/voice stores incl. visual-only actionStatus, execution-hijack refusal, boot surface ×3, Cyber Cat states/gallery/delays ×3, speech prep + status-speech guard, payload utils, history utils, autonomy ceiling). |
| Laya System-1 engine | Partial | No server listening on `127.0.0.1:8000` (verified live: `test_laya_connection` → unreachable). All decisions route through the in-process keyword fallback (`fallback_calibrate`), which works: voice intent (snap/stats/volume/screenshot/research), task intensity (heavy keywords), risk scores. Live `evaluate_laya_decision` returns confident results via fallback (first call ~380ms incl. probe timeout, then ~8ms via shared 30s cooldown). The `source` field now honestly reports `laya_server` vs `laya_fallback_heuristics`. Pipeline engine refreshes on settings save. `score_tool_risk` currently has no call sites (dead path). **Unreachable-cooldown added**: after a failed probe, `decide()` skips HTTP for 30s (instant fallback) instead of paying the 350ms timeout per voice utterance — mock-server integration tests prove both paths. If a real Laya server ran on :8000, calibrated model probabilities would replace keyword heuristics (better disambiguation, nuance intensity) at ~15-35ms/call + HTTP — strictly better than fallback, and the cooldown makes server-down cost negligible either way. |
| Rust lib unit tests | Verified | 165/165 (autonomy & workspace containment, bridge framing/auth/deadlines, bounded directory listing & search, sensitive-path policy, secret redaction, attention wire format, and the previously verified models/settings/tts suites). |
| Rust integration suites (24 files: activity, agent, browser bridge CDP, computer-use e2e, conpty, context, dev tools, e2e, engine, laya, model, pet window, privacy, proactive, security, skills, dictation, storage, uia/som, uia/som tools, vlm, voice assistant, voice, wakeword) | Verified | All green under `cargo test --tests` (139 passed + 1 ignored). |
| ComputerUse / perception / autonomy / approval gates | Partial | Covered by existing integration tests (computer_use_e2e, uia_som, security). No code changed in these systems. |
| Secret hygiene | Verified | `check-secrets` passes every commit (hook + verify step); DPAPI at rest added. |
| Verify script exit semantics | Fixed | `exit 0` explicit after success; grandchild-Chrome pipe caveat documented in script. Record actual exit code in run output. |

Known pre-existing issues found (not fixed here):
- `SettingsView.handleSave` silently flips privacy policy to allow cloud
  egress whenever a key is present. Recommend explicit consent UI change.
- Keys transit through the frontend (settings form state) — backend-only
  storage would require a credential-only IPC redesign.
- Three windows eagerly boot the full SPA (startup contention); lazy window
  creation deferred (IPC listener race risk documented in prior handoff).
- Boot GIF adds ~476 KB to every window document load (static asset).
- `test_model_connection` sends a real (tiny) inference prompt only when the
  user clicks Test — by design; not automatic on validation, so validation
  itself costs one GET /models only.
