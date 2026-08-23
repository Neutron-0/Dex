# DEX — Voice Subsystem & Universal Dictation (Phase 2 Foundation)

> **Module Location**: `src-tauri/src/voice/`
> **Authoritative Specification**: Revision 3.8

---

## 1. Overview & Architecture

The Voice Subsystem provides system-wide speech-to-text dictation and voice assistant capabilities across all active Windows applications.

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

## 3. Dictation Modes & State Machine

```
   [ Idle ]
      │  start_dictation(PushToTalk | Toggle)
      ▼
 [ Listening ] ──(cancel)──► [ CancellationRequested ] ──► [ Cancelled ]
      │                                                         │
      │ stop_dictation() or VAD silence hangover                │ (1.5s timeout)
      ▼                                                         ▼
[ Transcribing ] ──(cancel)─► [ CancellationRequested ]    [ Idle ]
      │
      ▼ (Text Injected)
   [ Idle ]
```

---

## 4. Latency Stage Telemetry & Benchmarking

### Measured Latency Classes

1. **Isolated Decoder Benchmark** (Synthetic audio in unit tests):
   - `MockAsr`: ~0-5 ms decode.
   - `VoskEngine` (Synthetic buffer): ~150-350 ms decode.
2. **Real Microphone End-to-End Latency** (Live microphone capture + VAD trimming + ASR decode + clipboard injection):
   - Target benchmark: `< 2000 ms` total on reference hardware.

| Stage | Description | Isolated / Unit Target | Real Mic Target (1-3s speech) |
|---|---|---|---|
| `capture_finalization_ms` | Speech stop / key release to buffer lock | < 5 ms | < 30 ms |
| `vad_ms` | RMS energy framing and silence trimming | < 2 ms | < 15 ms |
| `queue_wait_ms` | Background worker queue scheduling | < 1 ms | < 5 ms |
| `asr_ms` | Acoustic decode duration | ~150-350 ms (Vosk) | ~300-800 ms (Vosk small) |
| `formatting_ms` | Post-processing & cleanup | < 1 ms | < 10 ms |
| `injection_ms` | Clipboard paste + restore grace duration | 75 ms | 75-100 ms |
| **`total_latency_ms`** | **Total user-perceived dictation latency** | **~250-450 ms** | **~500-1100 ms** |

---

## 5. Cancellation Semantics & Measurement

Cancellation is split into two distinct, measured metrics:

1. **Cancellation Signal Dispatch Latency**:
   - `cancel_requested` atomic flag store and state transition to `CancellationRequested`: **< 5 ms** (Instantaneous).
2. **Actual Operation Stop Latency**:
   - Audio worker buffer drop & ASR chunk boundary exit: **< 50 ms** (Vosk checks atomic flag every 100ms chunk).
   - Guarantees no orphaned threads, no background decode CPU spin, and no delayed text injection.

---

## 6. Tauri IPC Interface

### Commands

- `start_dictation(mode: "push_to_talk" | "toggle") -> Result<String, String>`
- `stop_dictation() -> Result<Option<String>, String>`
- `cancel_dictation() -> Result<(), String>`
- `get_voice_state() -> Result<VoiceState, String>`

### Events (`voice:event`)

- `RecordingStarted { session_id, mode }`
- `AudioLevel { session_id, db, level }`
- `PartialTranscript { session_id, partial }`
- `TranscriptionReady { session_id, transcript, engine, duration_sec }`
- `DictationInserted { session_id, inserted_text, method, metrics }`
- `Cancelled { session_id, reason }`
- `Error { session_id, error }`
