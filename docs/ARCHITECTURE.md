# DEX System Architecture & Unified Topology

> **Specification**: Revision 3.8 (Authoritative Release)  
> **Target OS**: Windows 10 / 11 (Win32 Native APIs, DirectX/GDI, WASAPI)  
> **Framework**: Tauri v2, Rust 2021, React 18, TypeScript, Tailwind CSS, Zustand, React Flow  
> **Version**: `v0.3.0 Release`

---

## 1. Unified Subsystem Architecture (Revision 3.8)

Dex is an ambient, local-first intelligent assistant operating under strict single-engine authority with non-intrusive ambient awareness.

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                                  DEX APPLICATION TOPOLOGY                              │
├────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                        │
│   [ Audio Capture (WASAPI) ] ──► [ Local VAD ] ──► [ Offline ASR (Vosk / Whisper) ]    │
│                                                            │                           │
│                                                            ▼                           │
│                                   [ VoiceRouter (Fast Regex Router < 0.05ms) ]         │
│                                           │                      │                     │
│               Direct Deterministic Match  ▼                      ▼  Complex / Multi-Step│
│                                  [ Direct Native Tool ]    [ Execution Engine (LLM) ]  │
│                                           │                      │                     │
│                                           └──────────┬───────────┘                     │
│                                                      │                                 │
│                                                      ▼                                 │
│  ┌──────────────────────────────────────────────────────────────────────────────────┐  │
│  │                                 Activity Bus                                     │  │
│  │             (Normalized Milestones, Deduplicator, Bounded Timeline Store)        │  │
│  └──────────────────┬───────────────────────────────┬───────────────────────────────┘  │
│                     │                               │                                  │
│                     ▼                               ▼                                  │
│        [ Attention Policy Engine ]       [ Proactive Assistance Engine ]               │
│        (DND, Focused, Silent, Normal)    (60s Cooldowns, Suggestion Queue)             │
│                     │                               │                                  │
│                     ▼                               ▼                                  │
│        [ Desktop Pet Presence (Wisp) ]   [ Context Engine & Personalization ]          │
│        (Speech Bubbles, Reactive Moods)  (Win32 Window, Git Grounding, Casing)         │
│                                                                                        │
│  ┌──────────────────────────────────────────────────────────────────────────────────┐  │
│  │          PrivacyGate & Last-Network-Boundary Data Egress Policy                  │  │
│  │          (Guards Audio, Screen, Window Inspection, and Secret Redaction)          │  │
│  └──────────────────────────────────────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Core Subsystems

### Subsystem 1: Authoritative Execution Engine (`src-tauri/src/engine/`)
- Single point of execution authority for all complex, multi-step agent plans.
- Dynamic ReAct step synthesis, plan versioning, strict tool sandboxing, and manual approval gating.
- Full UI visual reflection via React Flow execution graphs and collapsible step accordions.

### Subsystem 2: Voice Foundation & Smart Dictation (`src-tauri/src/voice/`)
- **Audio Capture & VAD**: Low-latency WASAPI loopback/microphone capture with energy-based silence detection and automatic hangover buffering.
- **ASR Pipeline**: Fully offline speech recognition via Vosk and Whisper GGML models.
- **Smart Formatting**: Filler word removal, spoken punctuation translation, developer casing (`camelCase`, `snake_case`, `PascalCase`, `kebab-case`), backspacing corrections ("scratch that"), and local personal dictionaries.

### Subsystem 3: Deterministic Voice Assistant (`src-tauri/src/voice/router.rs`)
- Zero-latency deterministic regex router ($< 0.05\text{ ms}$) matching system controls, window actions, app launches, and screenshots.
- Fallback to Execution Engine for compound, conditional, or conversational prompts.

### Subsystem 4: Attention & Activity Timeline (`src-tauri/src/activity/`, `src-tauri/src/attention/`)
- **Activity Bus**: Strong-typed normalization of execution milestones, agent log signals, and system events.
- **Attention Policy**: Interrupt level management respecting `DoNotDisturb`, `Focused`, `Silent`, and `Normal` modes with per-category cooldowns.

### Subsystem 5: External Coding Agent Awareness (`src-tauri/src/agents/`)
- Non-invasive observation of Cursor and Claude Code processes via incremental log tailing and confidence scoring.
- Resolves external agent state without injecting foreign code or compromising isolation.

### Subsystem 6: Privacy, Onboarding & Security Hardening (`src-tauri/src/privacy/`, `src-tauri/src/onboarding/`)
- **PrivacyGate**: Fine-grained capability checks for audio, screen capture, window inspection, and workspace reading.
- **DataEgressPolicy**: Last-boundary outbound network validation enforcing local-only mode and zero secret leakage (`SecretRedactor`).
- **OnboardingWizard**: Safe initial setup, permission granting, and environment hardware validation.

### Subsystem 7: Context Engine & Personalization (`src-tauri/src/context/`, `src-tauri/src/personalization/`)
- Native Win32 foreground window and Git workspace grounding with TTL-bounded caching ($5\text{s}$).
- User-defined `AppStyleMapping` dynamically adjusting dictation casing to match active applications.

### Subsystem 8: Local Model Management & Hands-Free Mode (`src-tauri/src/models/`)
- Local filesystem discovery, chunked async downloads with cancellation, and warmup readiness validation.
- `DictationMode::Continuous`: Hands-free listening with non-teardown VAD auto-segmentation.

### Subsystem 9: Proactive Assistance & Pet Presence (`src-tauri/src/proactive/`, `src/features/pet/`)
- Non-intrusive rule matching with $60$-second cooldowns.
- Proactive suggestions require explicit user acceptance before delegating to the Execution Engine.
- Living vector wisp desktop companion rendering reactive expressions and contextual speech bubbles.
