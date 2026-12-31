# Hex Feature Parity Matrix for Dex (Windows)

**Reference:** [`anomalyco/hex`](https://github.com/anomalyco/hex) (MIT, `v3.9.1`)  
**Target OS:** Windows 10/11 x64 (AMD RX 6800 16 GB Vulkan + CPU fallback)

> **Status Legend**
> - **CODE COMPLETE, NOT TESTED LIVE**: Wired end-to-end (UI + IPC/CLI + backend + automated tests/mocks/fixtures). Not verified against live microphone, screen, GPU, or downloaded models.
> - **PARTIAL / CONTRACT ONLY**: UI, IPC, state machine, and validation implemented with tests; live OS/runtime engine step (e.g., ONNX tagger inference, WASAPI loopback audio mux, `Windows.Media.Ocr` execution, MP3/MP4 demuxing) remains to be implemented and tested live.
> - **EXCLUDED**: Explicitly out of scope per project rules (macOS/Linux/Android/iOS, Hex updater/branding, remote cloud dictation, OpenCode-specific routing).

---

## 1. Dictation Core & Models (M1 & M2)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Parakeet model download (size, progress, cancel, SHA-256, error) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `VoiceView` / `OnboardingWizard` -> `get_parakeet_status`, `download_parakeet_model`, `cancel_parakeet_download` | `downloads.rs` fake HTTP server tests (fresh, resume 206, 200 fallback, bad SHA-256, 503, cancel) |
| CleanupTaggerV3.1 ONNX download (size, progress, cancel, SHA-256) | Yes | **PARTIAL / CONTRACT ONLY** (download/verify complete; ONNX sequence-tagger inference not yet wired, `loaded: false` reported honestly) | **M1** | `VoiceView` / `OnboardingWizard` -> `get_cleanup_model_status`, `download_cleanup_model`, `cancel_cleanup_download` | `downloads.rs` tests + `phase3_tests::voice_blocks_destructive_skills_and_reports_honest_cleanup_status` |
| Microphone selector & live level meter | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `VoiceView` / `OnboardingWizard` -> `list_audio_input_devices` + `voice:event` `AudioLevel` | `VoiceView` + `DictationHUD` |
| Configurable shortcuts with conflict detection | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `SettingsView` (Voice) -> `check_hotkey_conflicts`, `save_app_settings` | `commands::settings::tests::hotkey_conflict_detector_catches_duplicates_and_reserved` |
| Hold-to-talk / Tap-to-toggle switch | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `VoiceView` -> `settings.dictation_trigger_mode` | `lib.rs` panic-guarded hold handler + `VoicePipeline` |
| Language & Polish (on/off, timeout) settings UI | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `VoiceView` -> `settings.dictation_polish_enabled`, `dictation_polish_timeout_ms` | `phase3_tests::polish_timeout_falls_back_cleanly_to_layer2` |
| Vocabulary, Replacements & Snippets UI | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `VoiceView` -> `add_dictionary_term`, `add_dictation_replacement`, `add_dictation_snippet` (`cue` fix) | `dictionary.rs` + `dictation_flow_tests` |
| Per-app profiles UI (chat casual, email formal, editors/terminals literal) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `ContextInspectorView` -> `set_app_style_mapping`, `AppWritingStyle` | `context_tests` + `dictation_flow_tests` |
| Dictation History screen (search, raw vs cleaned, copy, re-paste, delete, clear, retention) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `VoiceView` -> `search_dictation_history` (`final_text` fix), `paste_last_dictation`, `clear_dictation_history`, `set_dictation_history_retention` | `dictation_flow_tests::clipboard_restore_sequence_and_history_retention` |
| Non-focus-stealing recording overlay (`Recording`, `Processing`, `Done`, `Failed`) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `DictationHUD` (`overlay` window `set_ignore_cursor_events(true)`) <- `voice:event` | `voiceStore` + `DictationHUD` |
| Dynamic `Escape` capture ONLY while recording | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `lib.rs`: registers `Escape` only when `Listening`/`Transcribing`/`Routing`, unregisters on idle | Dynamic registration loop in `lib.rs` |
| Paste Last Dictation (`Ctrl+Alt+V`) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M1** | `lib.rs` global shortcut + `VoiceView` button -> `paste_last_dictation` | `pipeline::paste_last_dictation` |
| Full Hex speech model picker + custom `.gguf` import | Yes | **CODE COMPLETE, NOT TESTED LIVE** (catalog + GGUF header validation; downloading non-Parakeet weights excluded) | **M2** | `VoiceView` -> `list_speech_models`, `import_custom_asr_model`, `switch_speech_model` | `catalog::tests::gguf_validation_accepts_magic_and_rejects_bad_files` |
| Live text while speaking (streaming partials) | Yes | **PARTIAL / CONTRACT ONLY** (UI renders `PartialTranscript` in `DictationHUD`; `transcribe-cpp` Parakeet streaming callback pending live runtime) | **M2** | `DictationHUD` <- `VoiceEvent::PartialTranscript` | `voiceStore` + `DictationHUD` |
| Ordered output steps per app/website (replacements -> built-in cleanups -> approval-gated user scripts -> local Holo rewrite) | Yes | **CODE COMPLETE, NOT TESTED LIVE** (script execution fails closed unless approved) | **M2** | `VoiceView` -> `get_output_pipeline`, `save_output_pipeline` | `output_pipeline::tests::ordered_pipeline_applies_overrides_and_gates_unapproved_scripts` |
| Command Mode on selected text with undo (`Ctrl+Alt+C`) | Yes | **CODE COMPLETE, NOT TESTED LIVE** (15s timeout + cancel check added) | **M2** | `lib.rs` + `SettingsView` -> `VoiceSessionType::Command` | `pipeline.rs` timeout & cancel checks |

---

## 2. Screenshots, Screen Recording & Annotate (M3)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Area, window, and full-screen screenshot capture | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M3** | `CaptureView` -> `capture_screenshot(mode)` (PrivacyGate enforced) | `capture::tests` |
| Screenshot copy, save, and opt-in 7-day screenshot history | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M3** | `CaptureView` -> `get_screenshot_history`, `set_screenshot_history_enabled`, `delete_screenshot_history_item`, `clear_screenshot_history` | `capture::tests::screenshot_history_defaults_off_prunes_7d_and_recording_requires_consent` |
| Still Image Editor (pen, box, redact, text, clear, PNG export) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M3** | `CaptureView` canvas -> `save_edited_screenshot` | `CaptureView` + `capture.rs` |
| Copy text from screen (OCR) | Yes | **PARTIAL / CONTRACT ONLY** (IPC + file validation + UI; live `Windows.Media.Ocr` extraction pending desktop test) | **M3** | `CaptureView` -> `ocr_screen_region` | `commands/capture.rs` |
| Standalone Screen Recording (off by default, consent gate, visible indicator) | Yes | **PARTIAL / CONTRACT ONLY** (state machine + consent gate + UI indicator; live MP4 video encoder pending desktop test) | **M3** | `CaptureView` -> `start_screen_recording`, `stop_screen_recording` | `capture::tests` |
| Annotate (draw + text bundle `.dexannotation`, off by default, visible indicator) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M3** | `CaptureView` -> `save_annotation_package` | `capture::tests` |

---

## 3. Meetings & File Transcription (M4)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Meeting recorder (off by default, consent reminder) | Yes | **PARTIAL / CONTRACT ONLY** (consent-gated state machine + UI; live WASAPI loopback capture pending desktop test) | **M4** | `MeetingsView` -> `start_meeting_recording`, `stop_meeting_recording` | `meetings::tests::meeting_consent_search_and_wav_fixture_decode` |
| Local meeting transcript with speaker labels (`You` / `Them`), notes, and search | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M4** | `MeetingsView` -> `list_meetings`, `update_meeting_notes`, `delete_meeting` | `meetings::tests` |
| Transcribe audio & video files (WAV, MP3, FLAC, OGG, M4A/MP4) | Yes | **PARTIAL / CONTRACT ONLY** (built-in PCM16 WAV fixture decoder + extension validation; MP3/MP4 demux + live Parakeet ASR run pending) | **M4** | `MeetingsView` -> `transcribe_media_file` | `meetings::tests::meeting_consent_search_and_wav_fixture_decode` |

---

## 4. Developer Surface & Assistant Integration (M5)

| Feature | Windows in Hex | Dex Status | Milestone | UI Entry Point / Call Chain | Test / Proof |
|---|---|---|---|---|---|
| Control CLI (`dex status`, `dictation`, `paste-last`, `transcribe`, `meetings`, `history`, `vocabulary`, `model`, `settings`, `mcp`) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M5** | `main.rs` -> `cli::parse_cli_args` / `cli::run_cli` | `cli::tests::cli_parser_handles_all_hex_parity_subcommands` |
| Authenticated local HTTP API bound strictly to `127.0.0.1` | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M5** | `native/local_bridge.rs` (`/api/status`, `/api/goal`, `/api/dictation/history`, `/api/meetings`, `/api/capture/history`) | `local_bridge.rs` unit & scope tests |
| Local MCP server (`dex mcp` stdio: `list_meetings`, `search_transcripts`, `get_transcript`, `get_meeting_notes`) | Yes | **CODE COMPLETE, NOT TESTED LIVE** | **M5** | `dex mcp` -> `mcp_server::run_stdio_server` | `mcp_server::tests::mcp_stdio_round_trip_fences_untrusted_data` |
| Dex Assistant tools (`ocr_screenshot`, `search_meetings`, `get_meeting_notes`, fenced `<untrusted_data>`) | N/A (Dex) | **CODE COMPLETE, NOT TESTED LIVE** | **M5** | `tools/hex_tools.rs` registered in `ToolRegistry` | `ToolRegistry` + `wrap_untrusted_data` |

---

## 5. Excluded Features

- **Typing / Mobile swipe engine, macOS / Linux / iOS / Android code, Hex updater, Hex branding**: **EXCLUDED**.
- **Remote Cloud Dictation / cloud ASR APIs / `opencode-ai` routing**: **EXCLUDED** (local-first constraint; Dex delegates coding to `agy` / `claude` / `codex`).
