# DEX — Local Model Management & Hands-Free Continuous Mode (Phase 9)

> **Specification**: Revision 3.8  
> **Module Location**: `src-tauri/src/models/`, `src-tauri/src/voice/`  
> **Status**: `IMPLEMENTED + VERIFIED`

---

## 1. Local Model Management Architecture

Dex operates on a **Local-First, Offline-Capable** architectural principle. Model binaries for ASR, local SLM/LLMs, and multimodal visual companions are cataloged, inspected, downloaded, and validated entirely on the local system.

```
┌────────────────────────────────────────────────────────┐
│                   ModelCatalog                         │
│ (Vosk Small, Vosk Large, Whisper GGML, MiniCPM-V 2.6)  │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│                   ModelManager                         │
│  - Directory Discovery & Local Size Calculation        │
│  - Background Download Manager (Progress Broadcast)    │
│  - Cancellation Signals & Warm-Up Validation           │
│  - Active Engine State Switcher                        │
└──────────────────────────┬─────────────────────────────┘
                           │
             ┌─────────────┴─────────────┐
             ▼                           ▼
    [ ModelManagementView ]     [ VoicePipeline / ASR ]
    (Frontend UI Projection)    (Inference Engine Swap)
```

---

## 2. Supported Model Specifications

| Model Identifier | Category | Size | Engine Format | Target Use Case |
|---|---|---|---|---|
| `vosk-small-en-us` | ASR | 40 MB | Vosk Small (0.15) | Real-time offline dictation & instant voice routing (< 50MB RAM) |
| `vosk-en-us-0.22` | ASR | 1,800 MB | Vosk Large (0.22) | High-accuracy technical transcription & software vocabulary |
| `whisper-base-en-ggml`| ASR | 148 MB | Whisper.cpp GGML | Quantized Whisper speech-to-text |
| `whisper-small-en-ggml`| ASR | 488 MB | Whisper.cpp GGML | High-precision Whisper quantized dictation |
| `minicpm-v-2_6` | Vision / SLM | 5,800 MB | MiniCPM-V 2.6 | On-device multimodal desk companion, screen grounding, and visual chat |

---

## 3. Hands-Free Continuous Listening Mode

### Operating Principles:
- `DictationMode::Continuous`: The audio capture device stays active across multiple speech utterances without tear-down or reinitalization latency.
- **VAD Auto-Segmentation**: When speech energy rises above the threshold (e.g. $-45\text{ dB}$), recording begins. When speech pauses beyond the hangover duration (e.g. $600\text{ ms}$), the segment is automatically bounded, dispatched to the active ASR engine, and routed or injected.
- **Safety Enforcement**: Continuous listening is guarded by `PrivacyGate` (`allow_audio_capture`) and `CapabilityResolver` (`hands_free_active` is only enabled when `voice_enabled` is true).

---

## 4. Tauri IPC Commands

- `list_models`: Discovers and returns all catalog models with local disk status.
- `get_model_status`: Queries status (`NotInstalled`, `Installed`, `Downloading`, `Error`) of a specific model.
- `set_active_model`: Switches active ASR engine.
- `warmup_model`: Verifies readability and health of model binaries before active routing.
- `download_model`: Asynchronously streams/downloads model files while emitting `models:download_progress` events.
- `cancel_model_download`: Safely halts background download worker.
- `start_continuous_listening` / `stop_continuous_listening`: Toggles continuous hands-free listening session.
