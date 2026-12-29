# Dex Wispr-Flow-Style Dictation Plan

**Branch:** `feature/dictation`  
**Reference:** [`anomalyco/hex`](https://github.com/anomalyco/hex) (MIT)  
**Target Hardware:** Windows 10/11 x64, AMD RX 6800 (16 GB VRAM, Vulkan), 32 GB RAM

---

## 1. Study Summary of Hex

We inspected Hex's `README.md`, `docs/windows.md`, `docs/cleanup-v3-runtime.md`, `crates/hex-typing`, `src/parakeet.rs`, `src/transcription/{definitions,artifacts,models}.rs`, `src/windows/{dictation,paste,context}.rs`, `src/paste.rs`, `src/history.rs`, `src/dictation/cleanup/`, and `THIRD_PARTY_NOTICES.md`.

### Key Takeaways from Hex
- **Speech Engine:** `transcribe-cpp = "=0.6.0"` (MIT, patched to `anomalyco/transcribe.cpp` rev `e5570b1e4584eacfb075d245366dc22a940e0f6e`) with `vulkan` feature on Windows x64 and automatic CPU fallback.
- **Pinned Parakeet Models (CC-BY-4.0):**
  - `parakeet-unified-en-0.6b-Q8_0.gguf` (`731,357,568` bytes, ~697 MiB) — default English model.
  - `parakeet-tdt-0.6b-v3-Q8_0.gguf` (`739,508,576` bytes, ~705 MiB) — 25 European languages.
- **Warm Model Lifecycle:** Keep the model loaded in memory (`WarmTranscriber`) with optional idle unload (`free_memory_when_idle`), so release-to-paste avoids cold-start model loads.
- **Windows Dictation & Paste (`src/windows/dictation.rs`, `src/windows/paste.rs`):**
  - Hold-to-talk + Tap-to-toggle + Escape-to-cancel (in toggle mode).
  - Capture target HWND + PID at session start (`CaptureWindow`), refuse paste if focus changed or target is a password/shell field, and retain text in history.
  - Snapshot clipboard (`Text`, `Image`, `Files`, `Html`, `Empty`) + `GetClipboardSequenceNumber()` check before restoring so user copies made meanwhile are never overwritten.
  - Mark transient dictation clipboard entries (`exclude_from_history` / `exclude_from_cloud`).
- **3-Layer Cleanup (`src/dictation/cleanup/`):**
  - Schema-3 ONNX cleanup tagger (`HexCleanupTagger-3-onnx.zip`, `26,975,342` bytes, Apache-2.0) via `tract-onnx` `0.23.11` with CRF action decoding, pair-scored punctuation, casing, and permanent safety vetoes.
  - Always retain `raw_text` alongside `final_text` for undo/recovery.
- **History (`src/history.rs`):** Bounded local store, 7-day default retention, searchable, delete-all, retention off-switch, no audio saved by default.

---

## 2. Port / Rewrite / Skip Decisions

| Area | Decision | Rationale |
|---|---|---|
| **Step 0 fixes** (late task speech, `"stop"`/approvals audible, remove broken AEC + document fallback) | **Already landed** | Branched `feature/dictation` from `fix/voice-loop-and-aec` (`d021677`). |
| **`transcribe.cpp` + Parakeet Q8_0 GGUF** | **Port integration pattern, rewrite inside `src-tauri/src/voice/asr/`** | Add `ParakeetEngine` implementing Dex's `AsrEngine` trait using `transcribe-cpp = "=0.6.0"` (Vulkan + CPU fallback), warm singleton + optional idle unload, and consent-gated model downloader showing exact size (`~697 MiB` / `~705 MiB`) + SHA-256 verification. Vosk stays **only** for `"Hey Dex"` / `"stop"` / approval wake spotting. |
| **`crates/hex-typing`** | **Skip** | `hex-typing` is Hex's mobile swipe-typing / keyboard engine (`.hextm`, `.hxkg`, `.hxnm`), not desktop voice dictation. |
| **Dictation UX & Window/Clipboard Safety** | **Rewrite inside `voice/{pipeline,capture,injector,events}.rs` + `lib.rs`** | Extend Dex's existing `VoicePipeline` and `TextInjector`: add Hold + Toggle modes, configurable shortcut, Escape cancel, pre-roll ring buffer (no first-word clipping), HWND+PID focus guard, password-field detection (Win32 `ES_PASSWORD` / UIA `IsPassword`), generation-safe non-text clipboard snapshot/restore (`GetClipboardSequenceNumber`), `"Paste last dictation"` shortcut, and non-focus-stealing overlay (`Recording`, `Processing`, `Done`, `Failed`). Enforce strict isolation: while dictating, wake word, `"stop"`, voice approvals, and command routing ignore dictation audio. |
| **3-Layer Cleanup** | **Rewrite inside `voice/formatter.rs` + `voice/cleanup/`** | **Layer 1:** Dex's deterministic `DictationFormatter` (fillers, spoken punctuation, `PersonalDictionary`, replacements, snippets). **Layer 2:** Local `CleanupTaggerV3.1` ONNX (`tract-onnx = "=0.23.11"`, Apache-2.0) or deterministic fallback when not downloaded. **Layer 3:** Optional Holo3.1-4B `"Polish"` text-only rewrite via `127.0.0.1` `llama-server` with hard deadline (e.g. 2.5s), strict anti-injection / no-new-facts prompt, off by default, falling back to Layer 2 on timeout/error. Keep `raw_text` always. |
| **Personalisation & Command Mode** | **Extend `voice/dictionary.rs`, `personalization/`, `storage/`, `voice/pipeline.rs`** | Shared vocabulary for Parakeet biasing + cleanup; per-app profiles (chat casual, email formal, editors/terminals literal, never auto-Enter); spoken cue snippets; separate Command Mode shortcut (copy selection -> speak instruction -> Holo rewrite -> replace with undo); 7-day searchable SQLite/JSON dictation history with delete-all & off-switch (no audio). |
| **Hex UI / Rune / Annotate / Screen Recording / Meetings / Mobile / Updater / Remote Dictation** | **Skip (Out of scope)** | Dex keeps its own Tauri 2 + React 19 UI and existing features. |

---

## 3. Dependency & Model Licence Audit

| Component | Source / Pinned Version | Licence |
|---|---|---|
| `anomalyco/hex` (reference & ported logic) | `v3.9.1` | MIT |
| `transcribe-cpp` / `transcribe-cpp-sys` | `=0.6.0` (`anomalyco/transcribe.cpp` rev `e5570b1e...`) | MIT (ggml MIT, Silero VAD MIT, miniz MIT) |
| `parakeet-unified-en-0.6b-Q8_0.gguf` | `handy-computer/parakeet-unified-en-0.6b-gguf` rev `7e948f21...` | CC-BY-4.0 |
| `parakeet-tdt-0.6b-v3-Q8_0.gguf` | `handy-computer/parakeet-tdt-0.6b-v3-gguf` rev `85ac09ea...` | CC-BY-4.0 |
| `HexCleanupTagger-3-onnx.zip` (`CleanupTaggerV3.1`) | `anomalyco/hex` release `model-cleanup-tagger-3` | Apache-2.0 |
| `tract-onnx` / `tract-linalg` | `=0.23.11` | MIT OR Apache-2.0 |
| `arboard` | `3` (with `image-data` / Win32 clipboard APIs) | MIT OR Apache-2.0 |

All notices are recorded in [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md).
