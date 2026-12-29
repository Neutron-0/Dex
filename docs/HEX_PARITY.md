# Hex Feature Parity Matrix for Dex (Windows)

**Branch:** `feature/hex-complete` (branched from `feature/dictation` @ `83797af`)  
**Reference:** [`anomalyco/hex`](https://github.com/anomalyco/hex) (MIT, `v3.9.1`)  
**Target OS:** Windows 10/11 x64 (AMD RX 6800 16 GB Vulkan + CPU fallback)

> **Status Legend**
> - **WORKING**: Wired end-to-end (UI + IPC/CLI + backend + real-path test).
> - **BACKEND ONLY**: Implemented in Rust (`src-tauri/src/`), but missing Dex UI screens/controls or user-facing wiring.
> - **MISSING**: Not yet implemented in Dex.
> - **EXCLUDED**: Explicitly out of scope per project rules (macOS/Linux/Android/iOS, Hex updater/branding, remote cloud dictation, OpenCode-specific routing).

---

## 1. Dictation Core & Models (M1 & M2)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Parakeet model download (size, progress, cancel, SHA-256, error) | Yes | **BACKEND ONLY** | **M1** | `VoiceSettingsSection` / `OnboardingWizard` -> `get_parakeet_status`, `download_parakeet_model`, `cancel_parakeet_download` | `parakeet.rs` + real-path download/cancel IPC test |
| CleanupTaggerV3.1 ONNX download (size, progress, cancel, SHA-256) | Yes | **BACKEND ONLY** | **M1** | `VoiceSettingsSection` / `OnboardingWizard` -> `get_cleanup_model_status`, `download_cleanup_model` | `cleanup.rs` + download/status IPC test |
| Microphone selector & live level meter | Yes | **MISSING** (uses default device) | **M1** | `VoiceSettingsSection` -> `list_audio_input_devices`, `settings.voice_input_device` | Device enumeration test + UI render |
| Configurable shortcuts with conflict detection | Yes | **BACKEND ONLY** | **M1** | `VoiceSettingsSection` -> `check_hotkey_conflicts`, `save_app_settings` | Conflict detector unit + IPC test |
| Hold-to-talk / Tap-to-toggle switch | Yes | **BACKEND ONLY** | **M1** | `VoiceSettingsSection` -> `settings.dictation_trigger_mode` | `lib.rs` hotkey + `VoicePipeline` test |
| Language & Polish (on/off, timeout) settings UI | Yes | **BACKEND ONLY** | **M1** | `VoiceSettingsSection` -> `settings.dictation_polish_enabled`, `dictation_polish_timeout_ms` | `cleanup::polish_with_holo` + settings test |
| Vocabulary, Replacements & Snippets UI | Yes | **BACKEND ONLY** (terms UI exists; replacements & snippets missing) | **M1** | `VoiceSettingsSection` -> `add_dictionary_term`, `add_replacement`, `add_dictation_snippet` | `dictionary.rs` + `dictation_flow_tests` |
| Per-app profiles UI (chat casual, email formal, editors/terminals literal) | Yes | **BACKEND ONLY** | **M1** | `VoiceSettingsSection` -> `set_app_style_mapping`, `AppWritingStyle` | `context_tests` + `dictation_flow_tests` |
| Dictation History screen (search, raw vs cleaned, copy, re-paste, delete, clear, retention) | Yes | **BACKEND ONLY** | **M1** | `HistoryView` (Dictation tab) -> `search_dictation_history`, `paste_last_dictation`, `clear_dictation_history`, `set_dictation_history_retention` | `history.rs` + `dictation_flow_tests` |
| Non-focus-stealing recording overlay (`Recording`, `Processing`, `Done`, `Failed`) | Yes | **WORKING** (needs non-focus verification & Escape scoping) | **M1** | `DictationHUD` (`overlay` window `set_ignore_cursor_events(true)`) <- `voice:event` | `voiceStore` + `DictationHUD` |
| Dynamic `Escape` capture ONLY while recording | Yes | **BACKEND ONLY** (registered globally at startup) | **M1** | `lib.rs`: register `Escape` on `RecordingStarted`, unregister on `Idle`/`Cancelled`/`Error` | Hotkey registration lifecycle test |
| Paste Last Dictation (`Ctrl+Alt+V`) | Yes | **BACKEND ONLY** | **M1** | `lib.rs` global shortcut + History screen button -> `paste_last_dictation` | `pipeline::paste_last_dictation` test |
| Full Hex speech model picker (Parakeet v2/v3/Unified/Orukeet/Fluid, Whisper turbo, Qwen3-ASR 0.6B/1.7B, Cohere 2, Nemotron 3.5, Granite 5, etc.) + custom `.gguf` import | Yes | **MISSING** (only Parakeet Unified EN & v3) | **M2** | `VoiceSettingsSection` Model Picker -> `list_speech_models`, `import_custom_asr_model`, `switch_speech_model` | Model catalog + custom GGUF header validation test |
| Live text while speaking (streaming partials for streaming models) | Yes | **MISSING** | **M2** | `DictationHUD` <- `VoiceEvent::PartialTranscript` <- `ParakeetEngine` / `transcribe-cpp` stream | Streaming partial event test |
| Ordered output steps per app/website (replacements -> built-in cleanups -> sandboxed user scripts -> local Holo rewrite) | Yes | **MISSING** (no user script step or per-site ordered pipeline) | **M2** | `VoiceSettingsSection` Output Pipeline -> `OrderedOutputPipeline` + approval-gated JS/sandboxed scripts | Ordered pipeline + sandboxed script + approval test |
| Command Mode on selected text with undo (`Ctrl+Alt+C`) | Yes | **BACKEND ONLY** (UI settings/status missing) | **M2** | `lib.rs` + `VoiceSettingsSection` -> `VoiceSessionType::Command` -> `TextInjector::capture_selected_text` + Holo | Command Mode E2E test with mock Holo |

---

## 2. Screenshots, Screen Recording & Annotate (M3)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Area, window, and full-screen screenshot capture | Yes | **MISSING** (only agent `take_screenshot` tool exists) | **M3** | Tray / Capture toolbar / Hotkey -> `capture_screenshot(mode)` | PNG capture & bounds test |
| Screenshot copy, save, and opt-in 7-day screenshot history | Yes | **MISSING** | **M3** | Capture Card / Screenshot History -> `save_screenshot`, `copy_screenshot`, `list_screenshot_history` | History persistence & clipboard test |
| Still Image Editor (pen, arrow, box, text, redact, crop) | Yes | **MISSING** | **M3** | `CaptureEditor` modal -> canvas export -> `save_edited_screenshot` | Canvas/export & redaction unit test |
| Copy text from screen (OCR) | Yes | **MISSING** | **M3** | Capture picker (`OCR`) / `ocr_screen_region` (Windows `Windows.Media.Ocr`) | OCR engine test on fixture image |
| Standalone Screen Recording (MP4 + mic/system audio, off by default, visible indicator) | Yes | **MISSING** | **M3** | Capture toolbar / Tray -> `start_screen_recording`, `stop_screen_recording` | Recorder state machine + indicator test |
| Annotate (draw on canvas + talk, bundle transcript + frames, off by default, visible indicator) | Yes | **MISSING** | **M3** | `CaptureEditor` -> `Narrate` / `start_annotate`, `stop_annotate` | `.dexannotation` package & transcript test |

---

## 3. Meetings & File Transcription (M4)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Meeting recorder (mic + WASAPI system loopback audio, off by default, consent reminder) | Yes | **MISSING** | **M4** | `MeetingsView` -> consent modal -> `start_meeting_recording`, `stop_meeting_recording` | Consent gate + dual-track mixer test |
| Local meeting transcript with speaker labels (`You` / `Them` via mic vs loopback or diarization), notes, and search | Yes | **MISSING** | **M4** | `MeetingsView` -> `transcribe_meeting`, `generate_meeting_notes` (Holo), `search_meetings` | Fixture audio -> transcript -> search test |
| Transcribe audio & video files (WAV, MP3, FLAC, OGG, M4A/MP4) | Yes | **MISSING** | **M4** | `MeetingsView` / Transcribe File picker -> `transcribe_media_file` (`symphonia` -> 16 kHz -> `ParakeetEngine`) | Fixture WAV/MP3 decode + ASR test |

---

## 4. Developer Surface & Assistant Integration (M5)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Control CLI (`dex status`, `dictation`, `paste-last`, `transcribe`, `meetings`, `history`, `vocabulary`, `model`, `settings`) | Yes | **MISSING** | **M5** | `dex-cli` / subcommand in `main.rs` -> Local API (`127.0.0.1`) | CLI integration test against local API |
| Authenticated local HTTP API bound strictly to `127.0.0.1` | Yes | **BACKEND ONLY** (Dex has `local_bridge.rs` on `127.0.0.1:32123`, needs dictation/meeting/capture endpoints) | **M5** | `native/local_bridge.rs` + `BridgeTokensSection` | Loopback auth + endpoint integration test |
| Local MCP server (`dex mcp` stdio: `list_meetings`, `search_transcripts`, `get_transcript`, `get_meeting_notes`) | Yes | **MISSING** (Dex is an MCP client; needs read-only MCP server mode for meetings/history) | **M5** | `dex mcp` stdio transport | MCP JSON-RPC stdio round-trip test |
| Dex Assistant tools (`"take a screenshot and read it"`, `"what did we decide in the last meeting"`, fenced `<untrusted_data>`) | N/A (Dex) | **MISSING** | **M5** | `AgentTurnLoop` -> `ocr_screenshot` / `search_meetings` / `get_meeting_notes` | Tool execution + `<untrusted_data>` fencing test |

---

## 5. Other Hex Features & Proposed Exclusions

Features found in Hex (`README.md`, `src/labs.rs`, `docs/`) not listed above:
- **Wake-word + continuous voice assistant loop (`"Hey Dex"` / `"stop"` / voice approvals)**: Dex-specific, **WORKING** (`fix/voice-loop-and-aec`).
- **Caps Lock / Middle Mouse as dictation trigger & Launch at login**: Covered under **M1** configurable shortcuts & `AppSettings.auto_start`.
- **Recording audio cues / feedback sounds & volume**: Small polish item; can be included in **M1** (simple WebAudio/WAV chime on start/stop/error).
- **Typing / Mobile swipe engine (`crates/hex-typing`), macOS / Linux / iOS / Android code, Hex updater, Hex branding**: **EXCLUDED** per prompt rules.
- **Remote Cloud Dictation (`labs.remote_dictation`, OpenCode Console, Deepgram/ElevenLabs/OpenAI cloud ASR) & `opencode-ai` session routing (`crates/router`)**: **PROPOSED EXCLUSION** — conflicts with Dex's strict *fully local, zero cloud ASR/LLM keys* constraint and Dex's existing `coding_agent` delegation (`agy`/`claude`/`codex`). Will ask user to confirm before M2/M5.
