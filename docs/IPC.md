# DEX — IPC Command Reference & Event Stream Catalog

> **Specification**: Revision 3.8  
> **Status**: `v0.3.0 Release`

---

## 1. Tauri IPC Commands Catalog (34 Commands)

### Execution Engine
- `start_execution(prompt: string) -> ExecutionPlan`: Dispatches prompt to the authoritative ReAct planner.
- `cancel_execution(execution_id: string) -> bool`: Aborts active execution and child tool processes.
- `approve_step(execution_id: string, step_id: string) -> bool`: Grants approval for a pending gated step.
- `get_execution(execution_id: string) -> ExecutionPlan`: Retrieves full state of an execution.
- `get_execution_history() -> Vec<ExecutionPlan>`: Returns historical execution runs.
- `get_payload(payload_id: string) -> Option<String>`: Fetches truncated large step outputs.

### Voice & Dictation
- `start_dictation(mode: 'toggle' | 'push_to_talk')`: Begins a smart dictation session.
- `start_assistant(mode: 'toggle' | 'push_to_talk')`: Begins a voice assistant routing session.
- `start_continuous_listening()`: Begins hands-free continuous voice session.
- `stop_continuous_listening()`: Ends hands-free continuous voice session.
- `stop_dictation()`: Completes recording and flushes pending transcription.
- `cancel_dictation()`: Discards active recording without text injection.
- `get_voice_state() -> VoiceSessionState`: Queries current audio capture state.
- `get_dictionary() -> Vec<DictionaryTerm>`: Returns custom vocabulary and expansions.
- `add_dictionary_term(term: DictionaryTerm) -> bool`: Adds a term to local dictionary.
- `remove_dictionary_term(term_id: string) -> bool`: Removes a term from local dictionary.
- `get_language_profile() -> LanguageProfile`: Queries casing and punctuation settings.
- `update_language_profile(profile: LanguageProfile)`: Updates speech formatting rules.

### Activity & Attention
- `get_timeline_snapshot(limit: u32) -> Vec<ActivityItem>`: Queries bounded activity items.
- `clear_timeline()`: Flushes timeline memory.
- `get_attention_diagnostics() -> AttentionDiagnosticsSnapshot`: Queries mode and suppression stats.
- `set_attention_mode(mode: 'normal' | 'focused' | 'silent' | 'do_not_disturb')`: Updates attention mode.

### Coding Agents
- `get_agent_sessions() -> Vec<AgentSession>`: Queries live status of Cursor and Claude Code.
- `detect_agent_installations() -> Vec<AgentInstallation>`: Inspects filesystem for installed agents.

### Privacy & Onboarding
- `get_privacy_policy() -> PrivacyPolicy`: Queries current capability permissions.
- `update_privacy_policy(policy: PrivacyPolicy)`: Dynamically reconfigures privacy gate.
- `check_signal_access(signal: SignalType, purpose: PurposeTag) -> bool`: Validates signal capture permission.
- `resolve_feature_flags() -> EffectiveCapabilities`: Evaluates safe dependencies.
- `validate_egress_payload(payload: string, destination: string) -> Result<String, String>`: Validates egress and redacts secrets.
- `get_onboarding_status() -> OnboardingStatus`: Queries wizard completion state.
- `complete_onboarding(policy: PrivacyPolicy)`: Finalizes onboarding.
- `get_environment_report() -> EnvironmentReport`: Runs pre-flight hardware inspection.
- `reset_onboarding()`: Restores factory first-run state.

### Context & Personalization
- `get_context_snapshot() -> ContextSnapshot`: Returns Win32 window and Git repository context.
- `invalidate_context()`: Forces context cache eviction.
- `get_personalization_profile() -> PersonalizationProfile`: Returns app casing rules.
- `update_personalization_profile(profile: PersonalizationProfile)`: Updates app casing rules.
- `set_app_style_mapping(mapping: AppStyleMapping)`: Configures app-specific formatting.

### Local Model Management
- `list_models() -> Vec<ModelSpec>`: Returns catalog of available and installed local models.
- `get_model_status(model_id: string) -> ModelStatus`: Returns download/installed status.
- `set_active_model(model_id: string)`: Switches active ASR inference engine.
- `warmup_model(model_id: string) -> String`: Validates model readiness and preloads weights.
- `download_model(model_id: string)`: Asynchronously streams model file from repository.
- `cancel_model_download(model_id: string)`: Halts active background download.

### Proactive Assistance & Pet Presence
- `get_proactive_suggestions() -> Vec<ProactiveSuggestion>`: Retrieves fresh, non-intrusive suggestions.
- `dismiss_suggestion(suggestion_id: string) -> bool`: Dismisses a proactive suggestion.
- `accept_suggestion(suggestion_id: string) -> Option<String>`: Accepts a suggestion and returns the goal.
- `get_pet_state() -> PetPresenceState`: Queries mood and speech bubble.
- `set_pet_mood(mood: string)`: Explicitly sets pet expression.
- `set_pet_speech_bubble(bubble: Option<String>)`: Sets or clears pet speech bubble.

### System & Windows
- `get_system_stats() -> SystemStats`: Returns real-time CPU, RAM, battery metrics.
- `list_desktop_windows() -> Vec<WindowInfo>`: Enumerates active desktop top-level windows.

---

## 2. Real-Time Event Streams

| Event Name | Payload Type | Description |
|---|---|---|
| `execution:event` | `ExecutionEvent` | Plan updates, step starts, tool observations, and failures |
| `voice:event` | `VoiceEvent` | Live audio waveform levels, VAD state, partial and final transcripts |
| `activity:event` | `ActivityItem` | Normalized milestones published to timeline |
| `attention:decision` | `AttentionDecision` | Interruption level evaluations and suppressions |
| `pet:state` | `PetPresenceState` | Live pet mood and reactive speech bubbles |
| `models:download_progress`| `ModelDownloadProgress` | Real-time byte transfer progress ($0\%-100\%$) |
