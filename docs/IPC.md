# DEX — IPC Command Reference & Event Stream Catalog

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Total Registered Commands**: 95 Commands (core catalog below; bridge-token commands in Subsystem 11, memory commands in Subsystem 12)  
> **Real-Time Event Streams**: 11 Streams  
> **Status**: `v0.3.0 Release`

---

## 1. Tauri v2 IPC Request-Response Architecture

Dex uses typed IPC invocations through Tauri's binary serialization bridge, supporting async promises on the frontend and Tokio async handlers on the backend.

```mermaid
sequenceDiagram
    autonumber
    participant React as React 19 UI (Component / Store)
    participant Bridge as tauriBridge (safeInvoke / safeListen)
    participant Core as Tauri IPC Router
    participant Rust as Rust Command Handler (commands::*)
    participant Subsystem as Managed Subsystem (Arc<Mutex<T>>)

    React->>Bridge: safeInvoke('start_execution', { goal: '...' })
    Bridge->>Core: invoke('start_execution', payload)
    Core->>Rust: commands::execution::start_execution(state, payload)
    Rust->>Subsystem: Subsystem.lock().await.perform_action()
    Subsystem-->>Rust: Result<Success, Error>
    Rust-->>Core: Serialized JSON Response
    Core-->>Bridge: Promise Resolved (JSON DTO)
    Bridge-->>React: Strong-Typed TypeScript Object
```

---

## 2. Core Command Catalog (95 registered)

### Subsystem 1: Execution Engine (6 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `start_execution` | `goal: String` | `Result<String, String>` | Dispatches goal to ReAct planner and begins asynchronous run loop. |
| `cancel_execution` | `execution_id: String` | `Result<bool, String>` | Aborts active run and terminates active child tool tasks. |
| `approve_step` | `execution_id: String, step_id: String` | `Result<bool, String>` | Grants interactive user approval to a gated action. |
| `get_execution` | `execution_id: String` | `Result<Execution, String>` | Retrieves complete snapshot of an active or completed execution. |
| `get_execution_history` | `limit: Option<usize>` | `Result<Vec<ExecutionSummary>, String>` | Loads historical execution summaries from SQLite database. |
| `get_payload` | `payload_id: String` | `Result<Option<String>, String>` | Fetches large step observation payloads from memory/disk. |

### Subsystem 2 & 3: Voice, Smart Dictation & Router (12 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `start_dictation` | `mode: Option<String>` | `Result<String, String>` | Starts smart dictation session (`toggle` or `push_to_talk`). |
| `start_assistant` | `mode: Option<String>` | `Result<String, String>` | Starts voice assistant session for speech command execution. |
| `start_continuous_listening` | *None* | `Result<String, String>` | Begins hands-free continuous voice listening session. |
| `stop_continuous_listening` | *None* | `Result<(), String>` | Halts continuous voice listening session. |
| `stop_dictation` | *None* | `Result<String, String>` | Ends dictation recording and performs text injection. |
| `cancel_dictation` | *None* | `Result<(), String>` | Cancels audio capture without injecting transcribed text. |
| `get_voice_state` | *None* | `Result<VoiceSessionState, String>` | Returns current VAD and audio capture pipeline status. |
| `get_dictionary` | *None* | `Result<Vec<DictionaryTerm>, String>` | Retrieves user's custom personal dictionary terms. |
| `add_dictionary_term` | `term: DictionaryTerm` | `Result<bool, String>` | Persists custom word/acronym into personal dictionary. |
| `remove_dictionary_term` | `term_id: String` | `Result<bool, String>` | Deletes term from personal dictionary. |
| `get_language_profile` | *None* | `Result<LanguageProfile, String>` | Queries active spoken punctuation and casing rules. |
| `update_language_profile` | `profile: LanguageProfile` | `Result<(), String>` | Updates smart dictation formatting configuration. |

### Subsystem 4: Activity Timeline & Attention (4 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_timeline_snapshot` | `limit: Option<usize>` | `Result<Vec<ActivityItem>, String>` | Loads bounded milestone timeline from memory store. |
| `clear_timeline` | *None* | `Result<(), String>` | Flushes timeline memory buffer. |
| `get_attention_diagnostics` | *None* | `Result<AttentionDiagnosticsSnapshot, String>` | Queries suppression counts and attention state. |
| `set_attention_mode` | `mode: String` | `Result<(), String>` | Updates mode (`normal`, `focused`, `silent`, `do_not_disturb`). |

### Subsystem 5: External Coding Agents (2 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_agent_sessions` | *None* | `Result<Vec<AgentSession>, String>` | Returns live status and activity of Cursor and Claude Code. |
| `detect_agent_installations` | *None* | `Result<Vec<AgentInstallation>, String>` | Inspects system for installed external coding agent CLI tools. |

### Subsystem 6: Privacy & Onboarding (9 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_privacy_policy` | *None* | `Result<PrivacyPolicy, String>` | Queries active privacy permissions and local-only mode flag. |
| `update_privacy_policy` | `policy: PrivacyPolicy` | `Result<(), String>` | Updates PrivacyGate policy and persists to SQLite. |
| `check_signal_access` | `signal: SignalType, purpose: PurposeTag` | `Result<bool, String>` | Validates signal permission under active privacy gate. |
| `resolve_feature_flags` | *None* | `Result<EffectiveCapabilities, String>` | Evaluates effective feature capabilities. |
| `validate_egress_payload` | `payload: String, destination: String` | `Result<String, String>` | Inspects payload for secrets and enforces local-only egress. |
| `get_onboarding_status` | *None* | `Result<OnboardingStatus, String>` | Returns wizard completion status from SQLite kv_store. |
| `complete_onboarding` | `policy: PrivacyPolicy` | `Result<(), String>` | Marks onboarding complete and saves initial privacy policy. |
| `get_environment_report` | *None* | `Result<EnvironmentReport, String>` | Runs hardware and capability check. |
| `reset_onboarding` | *None* | `Result<(), String>` | Clears onboarding state to re-trigger wizard on next launch. |

### Subsystem 7: Context & Personalization (5 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_context_snapshot` | *None* | `Result<ContextSnapshot, String>` | Returns Win32 foreground window and Git context. |
| `invalidate_context` | *None* | `Result<(), String>` | Evicts cached context snapshot for instant refresh. |
| `get_personalization_profile` | *None* | `Result<PersonalizationProfile, String>` | Returns user preferences and app casing map. |
| `update_personalization_profile` | `profile: PersonalizationProfile` | `Result<(), String>` | Persists updated personalization profile to SQLite. |
| `set_app_style_mapping` | `mapping: AppStyleMapping` | `Result<(), String>` | Sets dictation formatting rule for specific application. |

### Subsystem 8: Local Model Management (6 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `list_models` | *None* | `Result<Vec<ModelSpec>, String>` | Returns catalog of models with download & installation status. |
| `get_model_status` | `model_id: String` | `Result<ModelStatus, String>` | Returns status for a specific model ID. |
| `set_active_model` | `model_id: String` | `Result<(), String>` | Switches active ASR inference model. |
| `warmup_model` | `model_id: String` | `Result<String, String>` | Pre-validates model weights on disk for fast startup. |
| `download_model` | `model_id: String` | `Result<(), String>` | Streams model chunked download via reqwest and extracts zip. |
| `cancel_model_download` | `model_id: String` | `Result<(), String>` | Cancels active background model download and deletes temp files. |

### Subsystem 9: Proactive Assistance & Pet Presence (6 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_proactive_suggestions` | *None* | `Result<Vec<ProactiveSuggestion>, String>` | Returns active proactive suggestions with cooldowns. |
| `dismiss_suggestion` | `suggestion_id: String` | `Result<bool, String>` | Dismisses a suggestion from feed. |
| `accept_suggestion` | `suggestion_id: String` | `Result<Option<String>, String>` | Accepts suggestion and returns executable goal. |
| `get_pet_state` | *None* | `Result<PetPresenceState, String>` | Returns current pet mood and speech bubble. |
| `set_pet_mood` | `mood: String` | `Result<(), String>` | Updates pet expression (`idle`, `working`, `happy`, `error`). |
| `set_pet_speech_bubble` | `bubble: Option<String>` | `Result<(), String>` | Sets or clears contextual pet speech bubble. |

### Subsystem 10: System Telemetry & Windows Control (4 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_system_stats` | *None* | `Result<SystemStats, String>` | Returns real-time CPU, RAM, and battery metrics. |
| `list_desktop_windows` | *None* | `Result<Vec<WindowInfo>, String>` | Enumerates visible top-level desktop windows. |
| `get_app_settings` | *None* | `Result<AppSettings, String>` | Loads AI provider and audio configuration from SQLite. |
| `save_app_settings` | `settings: AppSettings` | `Result<(), String>` | Persists AI provider and audio settings to SQLite. |

---

## 3. Real-Time Event Broadcast Streams

```mermaid
flowchart LR
    subgraph RustEmitters ["Rust Subsystems"]
        ExecSrc["ExecutionRuntime"]
        VoiceSrc["VoicePipeline"]
        ActSrc["ActivityBus"]
        PolicySrc["AttentionPolicy"]
        PetSrc["ProactiveEngine"]
        ModelSrc["ModelManager"]
        HotkeySrc["GlobalShortcutHandler"]
        SomSrc["Set-of-Mark Overlay"]
    end

    subgraph EventStreams ["Tauri Event Streams"]
        E1["execution:event"]
        E2["voice:event"]
        E3["activity:event"]
        E4["attention:decision"]
        E5["pet:state & proactive:suggestions"]
        E6["models:download_progress"]
        E7["hotkey:trigger"]
        E8["overlay:badges"]
        E9["overlay:highlight"]
        E10["overlay:point"]
    end

    subgraph FrontendListeners ["React 19 Stores & Listeners"]
        L1["useExecutionStore & useChatStore & useGraphStore"]
        L2["useVoiceStore (Dictation HUD)"]
        L3["useActivityStore (Timeline Feed)"]
        L4["useAttentionStore (Diagnostics)"]
        L5["usePetStore & useProactiveStore"]
        L6["useModelStore (Progress Bar)"]
        L7["App.tsx (Global Shortcut Router)"]
        L8["SomOverlay (Set-of-Mark grid)"]
    end

    ExecSrc --> E1 --> L1
    VoiceSrc --> E2 --> L2
    ActSrc --> E3 --> L3
    PolicySrc --> E4 --> L4
    PetSrc --> E5 --> L5
    ModelSrc --> E6 --> L6
    HotkeySrc --> E7 --> L7
    SomSrc --> E8 & E9 & E10 --> L8
```
