# DEX — Privacy Architecture, Signal Permissions, Data Egress & Security Hardening (Phase 7)

> **Specification**: Revision 3.8  
> **Module Location**: `src-tauri/src/privacy/`, `src-tauri/src/onboarding/`  
> **Status**: `IMPLEMENTED + VERIFIED`

---

## 1. Core Privacy Philosophy & Boundary Guarantees

Dex is architected around **strict local-first data minimization and backend-authoritative enforcement**:
1. **Local-First Default**: Speech recognition (Vosk), deterministic routing, intent decomposition, and activity observation execute 100% locally on the user's workstation.
2. **Zero Unconsented Cloud Egress**: Outbound network requests are intercepted and evaluated by `DataEgressPolicy` at the last network boundary. When `local_only_mode` is enabled, all cloud endpoints (`api.openai.com`, `api.anthropic.com`, etc.) are unconditionally rejected. Local endpoints (`localhost:11434`, `127.0.0.1`, IPC) remain permitted.
3. **Secret Redaction Engine**: Zero-dependency `SecretRedactor` scans prompts, logs, diagnostics, and outbound payloads for API keys (`sk-...`, `sk-ant-...`), GitHub tokens (`ghp_...`), Bearer tokens, private keys (`BEGIN PRIVATE KEY`), and credentials, redacting them to `[REDACTED_SECRET]` before persistence or transmission.
4. **No Passive Surveillance**: Screen capture, clipboard monitoring, and full prompt scraping are prohibited by default in data contracts and require explicit opt-in permissions.

```
[ Context / Signal Ingestion ]
               │
               ▼
      [ ContextRequest ]  (SignalType + PurposeTag + RequestedFields)
               │
               ▼
       [ PrivacyGate ]    (Evaluates PrivacyPolicy & local_only_mode)
         ├── Permitted ──► Ingestion / Tool Execution
         └── Denied    ──► Blocked with explicit PrivacyError
               │
               ▼ (On Outbound Cloud Calls)
     [ DataEgressPolicy ] (Last-Network-Boundary Secret Scanning & Egress Policy)
         ├── Local / Allowed ──► Safe Payload Dispatched
         └── Cloud/Secret/LocalMode ──► Blocked with EgressError
```

---

## 2. Signal Types & Purpose Tags

### Signal Types (`SignalType`)
- `AudioCapture`: Microphone input used solely for Vosk offline speech-to-text (Default: `true`).
- `ScreenCapture`: Desktop screen capture tool (Default: `false`).
- `ForegroundApp`: Active process name for context-aware dev casing (Default: `true`).
- `WindowTitle`: Active window title query (Default: `true`).
- `SelectedText`: Active highlighted text for dictation insertion (Default: `true`).
- `ClipboardRead`: System clipboard reading (Default: `false`).
- `WorkspaceInspection`: Workspace directory context (Default: `true`).
- `AgentObservation`: Non-invasive process presence and incremental log tailing for Cursor/Claude Code (Default: `true`).
- `CloudProviderEgress`: Outbound network requests to OpenAI / Anthropic / Gemini (Default: `false`).
- `Telemetry`: Anonymous diagnostic telemetry (Default: `false`).

### Purpose Tags (`PurposeTag`)
- `Dictation`: Push-to-talk speech to formatted text.
- `DirectTool`: Fast deterministic tool execution.
- `AgentObservation`: External coding agent milestone monitoring.
- `Planning`: ReAct execution engine planning steps.
- `Diagnostics`: Audio levels and environment inspection.
- `UserPrompt`: Interactive chat interface.

---

## 3. Data Sensitivity Tiers (`DataSensitivity`)
1. `Public` ($0$): Non-sensitive generic queries, UI commands.
2. `Internal` ($1$): System stats, local application names, device metrics.
3. `Confidential` ($2$): File contents, workspace paths, personal dictionary terms.
4. `Restricted` ($3$): High-security source files, system configuration.
5. `Secret` ($4$): API keys, private keys, authentication tokens, passwords (Unconditionally blocked from egress).

---

## 4. Feature Flags & Dependency Resolution (`src-tauri/src/privacy/flags.rs`)

Optional subsystems can be dynamically enabled or disabled. `CapabilityResolver` strictly enforces subsystem dependencies:
- `hands_free_active` resolved to `false` if `voice_enabled == false` or `allow_audio_capture == false`.
- `cloud_fallback_active` resolved to `false` if `local_only_mode == true` or `allow_cloud_egress == false`.
- `agent_monitoring_active` resolved to `false` if `allow_agent_observation == false`.
- `attention_active` resolved to `false` if `timeline_enabled == false`.

---

## 5. Provider Health & Effective Capabilities (`src-tauri/src/onboarding/`)

Provider readiness is strictly backend-owned. The frontend projection receives calculated `EffectiveCapabilities` and `ProviderHealth`:
- `Ready`: Operational and verified.
- `Degraded(String)`: Local endpoint reachable but idle or unconfigured.
- `Unavailable(String)`: Missing model files or blocked by `local_only_mode`.
- `NotConfigured`: Missing required API credentials.

---

## 6. Onboarding & First-Run Wizard (`src-tauri/src/onboarding/`)

When Dex is launched for the first time (`onboarding.json` absent or incomplete), the interactive `OnboardingWizard` overlay guides the user through 6 verification steps:
1. **Welcome & Local-First Philosophy**: Explains offline guarantees and data boundaries.
2. **Privacy Gate & Signal Permissions**: Granular opt-in toggles for microphone, window title query, coding agent awareness, and screen capture.
3. **AI Engine Selection**: Selection between Local Offline Engine, Ollama, and Cloud Providers with live health status badges.
4. **Hardware & Capability Verification**: Real-time inspection of default microphone device, Vosk model readiness, and calculated effective capabilities.
5. **Hotkey Verification**: Quick tutorial on `F8` (Smart Dictation) and `F9` (Voice Assistant).
6. **Confirmation & Launch**: Marks onboarding complete in `%APPDATA%/Dex/onboarding.json`.
