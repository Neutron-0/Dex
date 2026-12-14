# DEX — IPC Command Reference & Event Stream Catalog

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Total Registered Commands**: 95 Commands (complete catalog in §2 — every registered command is listed)  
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

### Subsystem 1: Execution Engine (9 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `start_execution` | `goal: String` | `Result<String, String>` | Dispatches the goal to the ReAct planner and begins the asynchronous run loop. |
| `start_execution_dry_run` | `goal: String` | `Result<String, String>` | Plans and simulates the goal without actuating anything; returns the id of the preview run. |
| `cancel_execution` | `execution_id: String` | `Result<(), String>` | Aborts the active run and terminates active child tool tasks cooperatively. |
| `pause_execution` | `execution_id: String` | `Result<(), String>` | Pauses a running execution (no new steps are dispatched). |
| `resume_execution` | `execution_id: String` | `Result<(), String>` | Resumes a paused execution. |
| `approve_step` | `execution_id: String, step_id: String, approved: bool` | `Result<(), String>` | Grants or denies the user decision for a gated step. |
| `get_execution` | `execution_id: String` | `Result<Option<Execution>, String>` | Retrieves the complete snapshot of an active or completed execution. |
| `get_execution_history` | `limit: Option<usize>` | `Result<Vec<ExecutionSummary>, String>` | Loads historical execution summaries from SQLite (limit clamped to 1-200). |
| `get_payload` | `execution_id: String, payload_key: String` | `Result<Option<Value>, String>` | Fetches a stored step observation payload. |

### Subsystem 2: Local Bridge Tokens (3 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_bridge_token_status` | *None* | `Result<BridgeTokenStatus, String>` | Reports whether the goal/read scoped bridge tokens exist (values are never returned). |
| `generate_bridge_token` | `scope: String` | `Result<String, String>` | Mints a least-privilege bridge token ("goal" or "read") and returns it once. |
| `revoke_bridge_token` | `scope: String` | `Result<(), String>` | Revokes a scoped bridge token on disk and in memory. Idempotent; if the file cannot be deleted it is emptied, so the token cannot be reused. |

### Subsystem 3: Semantic Memory (3 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_memories` | *None* | `Result<Vec<MemoryEntry>, String>` | Lists the semantic memories stored for the user. |
| `remember_memory` | `key: String, value: String` | `Result<(), String>` | Stores a semantic key/value fact in the local memory store. |
| `forget_memory` | `key: String` | `Result<(), String>` | Deletes a stored memory by key. |

### Subsystem 4: Settings & Provider Diagnostics (5 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_app_settings` | *None* | `Result<AppSettings, String>` | Loads the AI provider and audio configuration. |
| `save_app_settings` | `settings: AppSettings` | `Result<(), String>` | Persists the AI provider and audio settings; persistence failures are surfaced. |
| `test_llm_connection` | `settings: Option<AppSettings>` | `Result<String, String>` | Runs a minimal completion against the configured provider and reports the outcome. |
| `test_laya_connection` | `endpoint: Option<String>` | `Result<String, String>` | Probes the Laya decision endpoint and reports reachability. |
| `evaluate_laya_decision` | `transcript: String, endpoint: Option<String>` | `Result<Value, String>` | Classifies a voice transcript with the Laya engine (intent, confidence, source). |

### Subsystem 5: System Telemetry & Window Control (13 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_system_stats` | *None* | `SystemStats` | Returns real-time CPU, RAM and battery metrics. |
| `list_desktop_windows` | *None* | `Vec<WindowInfo>` | Enumerates visible top-level desktop windows. |
| `show_main_window` | *None* | `Result<(), String>` | Shows and focuses the main Dex window. |
| `hide_main_window` | *None* | `Result<(), String>` | Hides the main Dex window (the app keeps running in the tray). |
| `toggle_main_window` | *None* | `Result<bool, String>` | Toggles the main window and reports its new visibility. |
| `show_pet_window` | *None* | `Result<(), String>` | Shows the companion pet window. |
| `hide_pet_window` | *None* | `Result<(), String>` | Hides the companion pet window. |
| `toggle_pet_window` | *None* | `Result<bool, String>` | Toggles the companion pet window and reports its new visibility. |
| `get_pet_window_info` | *None* | `Result<PetWindowInfo, String>` | Returns the pet window position, size and visibility. |
| `save_pet_window_position` | `x: i32, y: i32` | `Result<(), String>` | Persists the pet window position (clamped to the monitor work area). |
| `pet_drag_start` | *None* | `Result<(), String>` | Marks the start of a pet drag so the window stops following the pointer. |
| `pet_drag_end` | *None* | `()` | Ends a pet drag and persists the final position. |
| `pet_window_geometry` | *None* | `Result<PetGeometry, String>` | Returns the pet window geometry used by the frontend for drag clamping. |

### Subsystem 6: Voice, Smart Dictation & Native TTS (16 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `start_dictation` | `mode: String` | `Result<String, String>` | Starts a smart dictation session ("toggle" or "push_to_talk"). |
| `start_assistant` | `mode: String` | `Result<String, String>` | Starts a voice assistant session for speech command execution. |
| `start_continuous_listening` | `session_type: Option<String>` | `Result<String, String>` | Begins hands-free continuous voice listening. |
| `stop_continuous_listening` | *None* | `Result<Option<String>, String>` | Halts continuous voice listening. |
| `stop_dictation` | *None* | `Result<Option<String>, String>` | Ends dictation recording and performs the text injection. |
| `cancel_dictation` | *None* | `Result<(), String>` | Cancels audio capture without injecting transcribed text. |
| `get_voice_state` | *None* | `Result<VoiceState, String>` | Returns the current VAD and audio capture pipeline status. |
| `get_dictionary` | *None* | `Result<Vec<String>, String>` | Retrieves the user's custom personal dictionary terms. |
| `add_dictionary_term` | `term: String` | `Result<(), String>` | Persists a custom word/acronym into the personal dictionary. |
| `remove_dictionary_term` | `term: String` | `Result<(), String>` | Deletes a term from the personal dictionary. |
| `get_language_profile` | *None* | `Result<LanguageProfile, String>` | Queries the active spoken punctuation and casing rules. |
| `update_language_profile` | `profile: LanguageProfile` | `Result<(), String>` | Updates the smart dictation formatting configuration. |
| `speak_native_tts` | `text: String, voice: Option<String>, engine: Option<String>, rate: Option<f32>` | `Result<(), String>` | Speaks text with the native TTS engine (Piper / SAPI). |
| `tts_status` | *None* | `Result<TtsStatus, String>` | Reports the native TTS engine availability and current voice. |
| `stop_native_tts` | *None* | `Result<(), String>` | Stops the current native TTS playback. |
| `list_native_voices` | *None* | `Result<Vec<NativeVoiceInfo>, String>` | Lists the voices available to the native TTS engine. |

### Subsystem 7: Activity Timeline & Attention (4 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_timeline_snapshot` | `limit: Option<usize>` | `Result<Vec<ActivityItem>, String>` | Loads the bounded milestone timeline from the activity store. |
| `clear_timeline` | *None* | `Result<(), String>` | Clears the timeline and persists the empty snapshot. |
| `get_attention_diagnostics` | *None* | `Result<DiagnosticSnapshot, String>` | Queries suppression counts and attention state. |
| `set_attention_mode` | `mode: String` | `Result<(), String>` | Updates the attention mode (normal, focused, silent, do_not_disturb); unknown modes are rejected. |

### Subsystem 8: External Coding Agents (2 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_agent_sessions` | *None* | `Result<Vec<AgentSession>, String>` | Returns the live status and activity of Cursor and Claude Code. |
| `detect_agent_installations` | *None* | `Result<Vec<AgentInstallation>, String>` | Inspects the system for installed external coding agent CLI tools. |

### Subsystem 9: Privacy & Data Portability (7 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_privacy_policy` | *None* | `Result<PrivacyPolicy, String>` | Queries the active privacy permissions and the local-only mode flag. |
| `update_privacy_policy` | `policy: PrivacyPolicy` | `Result<(), String>` | Updates the PrivacyGate policy and persists it. |
| `check_signal_access` | `signal: SignalType, purpose: PurposeTag, fields: Option<Vec<String>>` | `Result<bool, String>` | Validates a signal permission under the active privacy gate. |
| `resolve_feature_flags` | `flags: FeatureFlags` | `Result<ResolvedCapabilities, String>` | Evaluates the effective feature capabilities. |
| `validate_egress_payload` | `payload: String, destination: String` | `Result<String, String>` | Inspects the payload for secrets and enforces the local-only egress rule. |
| `export_user_data` | `destination: Option<String>` | `Result<String, String>` | Writes a redacted, human-readable export folder and returns its path. |
| `delete_user_data` | `include_settings: bool` | `Result<(), String>` | Deletes local history, memory, dictionary, timeline and (optionally) settings and learned skills; partial failures are reported. |

### Subsystem 10: Onboarding & Diagnostics (7 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_onboarding_status` | *None* | `Result<OnboardingStatus, String>` | Returns the wizard completion status. |
| `complete_onboarding` | `default_provider: String` | `Result<(), String>` | Marks onboarding complete and stores the selected provider. |
| `get_environment_report` | *None* | `Result<EnvironmentReport, String>` | Runs the hardware and capability check. |
| `reset_onboarding` | *None* | `Result<(), String>` | Clears the onboarding state to re-trigger the wizard on the next launch. |
| `run_preflight` | *None* | `Result<PreflightReport, String>` | Runs the startup preflight checks and returns their report. |
| `get_log_directory` | *None* | `String` | Returns the directory the app writes its logs to. |
| `open_log_directory` | *None* | `Result<(), String>` | Opens the log directory in the system file browser. |

### Subsystem 11: Context & Personalization (5 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_context_snapshot` | `purpose: Option<PurposeTag>` | `Result<ContextSnapshot, String>` | Returns the Win32 foreground window and Git context (privacy-gated). |
| `invalidate_context` | *None* | `Result<(), String>` | Evicts the cached context snapshot for an instant refresh. |
| `get_personalization_profile` | *None* | `Result<PersonalizationProfile, String>` | Returns the user preferences and the app casing map. |
| `update_personalization_profile` | `profile: PersonalizationProfile` | `Result<(), String>` | Persists the updated personalization profile. |
| `set_app_style_mapping` | `process_name: String, dev_case_mode: String` | `Result<(), String>` | Sets the dictation formatting rule for a specific application. |

### Subsystem 12: Local Model Management (9 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `list_models` | *None* | `Result<Vec<ModelSpec>, String>` | Returns the catalog of models with download and installation status. |
| `get_model_status` | `model_id: String` | `Result<ModelSpec, String>` | Returns the catalog entry and installation status of a model. |
| `set_active_model` | `model_id: String` | `Result<(), String>` | Switches the active ASR inference model. |
| `warmup_model` | `model_id: String` | `Result<String, String>` | Pre-validates the model weights on disk for a fast startup. |
| `download_model` | `model_id: String` | `Result<(), String>` | Streams the model download and extracts the archive. |
| `cancel_model_download` | `model_id: String` | `Result<(), String>` | Cancels an active background model download and deletes the temp files. |
| `fetch_available_models` | `provider: String, api_key: String, base_url: String` | `Result<Vec<ModelInfo>, String>` | Lists the models a provider offers for the given credentials. |
| `validate_provider` | `provider: String, api_key: String, base_url: String` | `ProviderValidationResult` | Validates provider credentials and classifies the failure (invalid key, rate limit, privacy block...). |
| `test_model_connection` | `provider: String, model: String, api_key: String, base_url: String` | `Result<ModelTestResult, String>` | Runs a minimal completion against a specific model. |

### Subsystem 13: Proactive Assistance & Pet Presence (6 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `get_proactive_suggestions` | *None* | `Result<Vec<ProactiveSuggestion>, String>` | Returns the active proactive suggestions with their cooldowns. |
| `dismiss_suggestion` | `suggestion_id: String` | `Result<bool, String>` | Dismisses a suggestion from the feed. |
| `accept_suggestion` | `suggestion_id: String` | `Result<Option<String>, String>` | Returns the executable goal for a suggestion without dismissing it; the frontend dismisses it only after the run starts. |
| `get_pet_state` | *None* | `Result<PetPresenceState, String>` | Returns the current pet mood and speech bubble. |
| `set_pet_mood` | `mood: String` | `Result<(), String>` | Updates the pet expression (idle, working, happy, error). |
| `set_pet_speech_bubble` | `bubble: Option<String>` | `Result<(), String>` | Sets or clears the contextual pet speech bubble. |

### Subsystem 14: Self-Engineering Skills (6 Commands)
| Command Name | Arguments | Return Type | Description |
|---|---|---|---|
| `list_skills` | *None* | `Result<Vec<SkillDefinition>, String>` | Lists the skill catalog (presets, bundled catalog skills and learned skills). |
| `get_skill` | `skill_id: String` | `Result<Option<SkillDefinition>, String>` | Returns one skill definition by id. |
| `read_skill_code` | `skill_id: String` | `Result<String, String>` | Returns the script source of a skill for inspection (8 MiB cap). |
| `execute_skill` | `skill_id: String, extra_args: Option<String>` | `Result<SkillExecutionResult, String>` | Executes a registered skill script (bounded to 30 s, output capped). |
| `learn_new_skill` | `name: String, description: String, triggers: Vec<String>, script_code: String` | `Result<SkillDefinition, String>` | Registers a user-authored skill after the destructive-pattern safety check. |
| `self_engineer_skill` | `intent: String, instruction: String` | `Result<SkillDefinition, String>` | Synthesizes, test-runs and auto-repairs a new skill; a still-failing skill is removed and reported. |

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
