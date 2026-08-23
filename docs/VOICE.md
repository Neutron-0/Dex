# DEX — Voice Subsystem & Universal Dictation (Phase 2 Foundation & Phase 3 Smart Dictation)

> **Module Location**: `src-tauri/src/voice/`
> **Authoritative Specification**: Revision 3.8

---

## 1. Overview & Architecture

The Voice Subsystem provides system-wide speech-to-text dictation, natural speech cleanup, spoken punctuation, and voice assistant capabilities across all active Windows applications.

```
[ Microphone (Hardware) ]
           │ (Native format / any sample rate)
           ▼
[ cpal Audio Worker Thread ]
           │
  StreamResampler (Linear interpolation downmix)
           │
  16 kHz Mono f32 Audio Buffer
           │
           ├───────────────────────────────┐
           ▼                               ▼
[ VAD / Silence Detector ]       [ Live Audio Level ]
 (30ms RMS frames, dBFS)          (Normalized 0.0 - 1.0)
           │                               │
           ▼                               ▼
  Trimmed Speech Audio             Tauri IPC (voice:event)
           │                               │
           ▼                               ▼
[ AsrEngine Trait (Vosk / Whisper) ]  [ React Dictation HUD ]
 (Offline Acoustic Decode)
           │
           ▼
[ CommandParser (Spoken Commands) ] ──► "scratch that" (Synthesizes backspaces)
           │ (Plain text)
           ▼
[ DictationFormatter (Speech Cleanup) ]
 ├── Vocal Filler Removal ("um", "uh", "er", "ah")
 ├── Spoken Punctuation ("comma" -> ",", "period" -> ".")
 ├── Word Collision Protection ("periodically", "questionable" preserved)
 ├── Sentence Capitalization & Spacing Polish
 ├── Developer Casing (camelCase, snake_case, PascalCase, kebab-case)
 └── PersonalDictionary (Local proper noun & technical vocabulary bias)
           │
           ▼
[ TextInjector ]
 (Paste with clipboard backup & restore / Win32 SendInput Unicode)
           │
           ▼
[ Active Windows Application ]
```

---

## 2. Pluggable ASR Abstraction (`src-tauri/src/voice/asr/mod.rs`)

```rust
pub trait AsrEngine: Send + Sync {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> AsrCapabilities;
    fn transcribe(&self, audio: &[f32], options: &AsrOptions) -> Result<Transcript, String>;
    fn cancel(&self);
    fn warmup(&self) -> Result<(), String>;
}
```

### Supported Engines & Provenance

1. **`VoskEngine`** (`src-tauri/src/voice/asr/vosk.rs`):
   - Fully offline acoustic model based on Kaldi (Alpha Cephei).
   - **License**: **Apache 2.0** (Vosk API and `vosk-model-small-en-us-0.15`).
   - **MinGW Runtime Dependencies**: `libgcc_s_seh-1.dll`, `libstdc++-6.dll`, `libwinpthread-1.dll` are licensed under **GCC Runtime Library Exception** (permissible for redistribution with commercial/open-source software).
   - Low memory footprint (~50-120 MB RAM).

2. **`WhisperEngine`** (`src-tauri/src/voice/asr/whisper.rs`):
   - OpenAI Whisper via `whisper-rs` / `whisper.cpp`.
   - **License**: **MIT License** (whisper.cpp / whisper-rs).
   - High accuracy across technical vocabulary, punctuation, and multi-language input.
   - Optional build feature: `--features whisper` (requires CMake and MSVC C++ toolchain at build time).

---

## 3. Smart Dictation Pipeline (`src-tauri/src/voice/formatter.rs`)

### Deterministic Speech Transformations

1. **Filler Word Removal**:
   - Strips hesitation markers (`um`, `uh`, `er`, `ah`, `umm`, `uhh`) while preserving adjoining punctuation on neighboring tokens.
2. **Spoken Punctuation Mapping**:
   - Multi-word phrases mapped first: `question mark` $\rightarrow$ `?`, `exclamation point` $\rightarrow$ `!`, `full stop` $\rightarrow$ `.`, `new paragraph` $\rightarrow$ `\n\n`, `new line` $\rightarrow$ `\n`, `open quote` $\rightarrow$ `"`, `close quote` $\rightarrow$ `"`, `open parenthesis` $\rightarrow$ `(`, `close parenthesis` $\rightarrow$ `)`.
   - Single-word punctuation: `period` $\rightarrow$ `.`, `comma` $\rightarrow$ `,`, `colon` $\rightarrow$ `:`, `semicolon` $\rightarrow$ `;`, `hyphen`/`dash` $\rightarrow$ `-`.
3. **Word Boundary & Collision Protection**:
   - Tokens containing punctuation roots are protected via word-boundary checks (e.g., `periodically`, `questionable`, `pointing`, `colonel`, `summary` are never corrupted).
4. **Sentence Capitalization & Spacing Polish**:
   - Automatically capitalizes the start of sentences following `. `, `? `, `! `, or newlines.
   - Normalizes spacing so punctuation touches the preceding word with a single space following.
5. **Developer Casing Modes**:
   - `camelCase`: `get user profile` $\rightarrow$ `getUserProfile`
   - `PascalCase`: `user auth service` $\rightarrow$ `UserAuthService`
   - `snake_case`: `current session id` $\rightarrow$ `current_session_id`
   - `kebab-case`: `chat step card` $\rightarrow$ `chat-step-card`

---

## 4. Spoken Command Parser (`src-tauri/src/voice/commands.rs`)

| Spoken Phrase | Action | Pass-through Rule |
|---|---|---|
| `"scratch that"` / `"delete that"` | Emits backspaces to remove the last dictated phrase | Exact / isolated match only |
| `"clear all"` / `"clear text"` | Emits `Ctrl+A` + `Backspace` | Exact match only |
| `"undo that"` / `"undo"` | Emits `Ctrl+Z` | Exact match only |
| `"meet on Tuesday, scratch that, Wednesday"` | Emits `"Wednesday"` (inline correction) | Strict comma separation required |
| `"please scratch that item off the list"` | Injects `"Please scratch that item off the list."` | General conversational prose passes through |

---

## 5. Local Personal Dictionary (`src-tauri/src/voice/dictionary.rs`)

- **Storage**: Stored locally on disk at `%APPDATA%/Dex/dictionary.json` with **zero cloud egress**.
- **Capabilities**:
  - `add_term(term)`: Case-insensitive technical term and proper noun enforcement (e.g. `Kubernetes`, `PostgreSQL`, `Zustand`).
  - `add_replacement(from, to)`: Multi-word phrase mapping (e.g. `vs code` $\rightarrow$ `VS Code`).
  - `remove_term(term)`: Instant local deletion.

---

## 6. Latency Stage Telemetry & Benchmarking

| Stage | Description | Isolated Target | Real Mic Target (1-3s speech) |
|---|---|---|---|
| `capture_finalization_ms` | Speech stop / key release to buffer lock | < 5 ms | < 30 ms |
| `vad_ms` | RMS energy framing and silence trimming | < 2 ms | < 15 ms |
| `queue_wait_ms` | Background worker queue scheduling | < 1 ms | < 5 ms |
| `asr_ms` | Acoustic decode duration | ~150-350 ms (Vosk) | ~300-800 ms (Vosk small) |
| `formatting_ms` | Smart Dictation speech cleanup & dictionary lookup | < 2 ms | < 5 ms |
| `injection_ms` | Clipboard paste + restore grace duration | 75 ms | 75-100 ms |
| **`total_latency_ms`** | **Total user-perceived dictation latency** | **~250-450 ms** | **~500-1100 ms** |

---

## 7. Tauri IPC Interface

### Commands

- `start_dictation(mode: "push_to_talk" | "toggle") -> Result<String, String>`
- `stop_dictation() -> Result<Option<String>, String>`
- `cancel_dictation() -> Result<(), String>`
- `get_voice_state() -> Result<VoiceState, String>`
- `get_dictionary() -> Result<Vec<String>, String>`
- `add_dictionary_term(term: String) -> Result<(), String>`
- `remove_dictionary_term(term: String) -> Result<(), String>`
- `get_language_profile() -> Result<LanguageProfile, String>`
- `update_language_profile(profile: LanguageProfile) -> Result<(), String>`

### Events (`voice:event`)

- `RecordingStarted { session_id, mode }`
- `AudioLevel { session_id, db, level }`
- `PartialTranscript { session_id, partial }`
- `TranscriptionReady { session_id, transcript, engine, duration_sec }`
- `DictationInserted { session_id, inserted_text, method, metrics }`
- `Cancelled { session_id, reason }`
- `Error { session_id, error }`
