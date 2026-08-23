# DEX — Privacy Architecture, Signal Permissions & Onboarding (Phase 7)

> **Specification**: Revision 3.8
> **Module Location**: `src-tauri/src/privacy/`, `src-tauri/src/onboarding/`

---

## 1. Core Privacy Philosophy & Guarantees

Dex is architected around **strict local-first data minimization**:
1. **Local-First Default**: Speech recognition (Vosk), deterministic routing, intent decomposition, and activity observation execute 100% locally on the user's workstation.
2. **Zero Unconsented Egress**: When `local_only_mode` is active, all network egress to cloud providers is intercepted and blocked at the Rust `PrivacyGate`.
3. **No Passive Surveillance**: Screen capture, clipboard monitoring, and full prompt scraping are prohibited by default in data contracts.

```
[ Context/Signal Ingestion ]
           │
           ▼
   [ ContextRequest ]  (SignalType + PurposeTag)
           │
           ▼
    [ PrivacyGate ]    (Checks PrivacyPolicy & local_only_mode)
      ├── Permitted ──► Ingestion / Tool Execution
      └── Denied    ──► Blocked with explicit PrivacyError
```

---

## 2. Signal Types & Purpose Tags

### Signal Types (`SignalType`)
- `AudioCapture`: Microphone input used solely for Vosk offline speech-to-text.
- `ScreenCapture`: Desktop screen capture tool (disabled by default; requires explicit invocation).
- `WindowInspection`: Active window title queries for context-aware developer casing.
- `AgentObservation`: Non-invasive process presence and incremental log tailing for Cursor/Claude Code.
- `CloudProviderEgress`: Outbound network requests to OpenAI / Anthropic / Gemini.
- `Telemetry`: Application metrics and error reporting (disabled by default).

### Purpose Tags (`PurposeTag`)
- `Dictation`: Push-to-talk speech to formatted text.
- `DirectTool`: Fast deterministic tool execution.
- `AgentObservation`: External coding agent milestone monitoring.
- `Planning`: ReAct execution engine planning steps.
- `Diagnostics`: Audio levels and environment inspection.
- `UserPrompt`: Interactive chat interface.

---

## 3. Onboarding & First-Run Coordinator (`src-tauri/src/onboarding/`)

When Dex is launched for the first time (`onboarding.json` absent or incomplete), the interactive `OnboardingWizard` overlay guides the user through 6 verification steps:
1. **Welcome & Local-First Philosophy**: Explains offline guarantees and data boundaries.
2. **Privacy Gate & Signal Permissions**: Granular opt-in toggles for microphone, window title query, coding agent awareness, and screen capture.
3. **AI Engine Selection**: Selection between Local Offline Engine, Ollama, and Cloud Providers.
4. **Microphone Check**: Live check of default input device and Vosk offline speech model.
5. **Hotkey Verification**: Quick tutorial on `F8` (Smart Dictation) and `F9` (Voice Assistant).
6. **Confirmation & Launch**: Marks onboarding complete in `%APPDATA%/Dex/onboarding.json`.
