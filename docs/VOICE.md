# DEX — Voice Subsystem (Phase 2 Foundation, Phase 3 Smart Dictation & Phase 4 Voice Assistant)

> **Module Location**: `src-tauri/src/voice/`
> **Authoritative Specification**: Revision 3.8

---

## 1. Mode Separation: Dictation vs Voice Assistant

Dex maintains a strict separation between **Universal Dictation** and **Voice Assistant**:

```
                              [ Microphone ]
                                     │
                             [ Audio Capture ]
                                     │
                             [ AsrEngine Decode ]
                                     │
             ┌───────────────────────┴───────────────────────┐
             ▼                                               ▼
   [ DICTATION MODE ]                              [ VOICE ASSISTANT MODE ]
 (session_type = Dictation)                      (session_type = Assistant)
             │                                               │
             ▼                                               ▼
    [ DictationFormatter ]                           [ VoiceRouter ]
     ├── Filler Removal                                      │
     ├── Spoken Punctuation             ┌────────────────────┴────────────────────┐
     ├── Developer Casing               ▼                                         ▼
     └── PersonalDictionary     [ Deterministic Match ]                  [ Complex / Ambiguous ]
             │                  (Direct Tool Dispatch)                   (ReAct Execution Engine)
             ▼                          │                                         │
      [ TextInjector ]                  ▼                                         ▼
 (Active Windows Application)   [ ToolValidator & Auth ]                  [ Planner -> Executor ]
                                        │                                         │
                                        ▼                                         ▼
                                [ Native Tool (Win32) ]                   [ Execution Graph & Chat ]
```

---

## 2. Deterministic Command Router (`src-tauri/src/voice/router.rs`)

### Fast Deterministic Actions (Zero LLM Overhead, `< 1 ms` match time)

| Spoken Phrase | Deterministic Action | Target Tool Invocation | Confirmation Feedback |
|---|---|---|---|
| `"Open VS Code"` / `"Launch Chrome"` | `OpenApp { app_name }` | `focus_window` / shell start | `"Opening Visual Studio Code."` |
| `"Close Spotify"` / `"Quit Discord"` | `CloseApp { app_name }` | `focus_window` + close | `"Closing Spotify."` |
| `"Focus Chrome"` / `"Switch to VS Code"` | `FocusApp { app_name }` | `focus_window` | `"Switching to Google Chrome."` |
| `"System stats"` / `"What is my CPU usage"` | `GetSystemStats` | `get_system_stats` | `"Retrieving system statistics."` |
| `"Take a screenshot"` / `"Capture screen"` | `TakeScreenshot` | `take_screenshot` | `"Taking screenshot."` |
| `"List windows"` / `"What windows are open"` | `ListWindows` | `list_windows` | `"Listing open windows."` |
| `"Cancel"` / `"Stop"` / `"Abort"` | `Cancel` | `cancel_execution` | `"Cancelled."` |

### Conservative Matching & ReAct Engine Fallback Rules

1. **Compound & Conditional Intents**:
   - `"Open VS Code and tell me what changed"` $\rightarrow$ **NOT deterministic**. Sent in its entirety to the Execution Engine.
   - `"Close Spotify but keep Chrome open"` $\rightarrow$ Sent to Execution Engine.
2. **Conversational & Meta Queries**:
   - `"Why did you close Spotify?"` $\rightarrow$ Sent to Execution Engine.
   - `"How do I take a screenshot?"` $\rightarrow$ Sent to Execution Engine.
3. **General Autonomous Requests**:
   - `"Summarize the latest git diff and create a commit"` $\rightarrow$ Sent to Execution Engine.

---

## 3. Authorization & Security Model

Even for fast deterministic shortcuts, commands **never** call OS APIs directly. They strictly adhere to the central authorization chain:

$$\text{Voice Transcript} \longrightarrow \text{VoiceRouter} \longrightarrow \text{ToolValidator} \longrightarrow \text{Permission Check} \longrightarrow \text{ExecutionAuthorization} \longrightarrow \text{Native Tool}$$

- **Correlation Identity**: Every voice action maintains correlation tracking:
  $$\text{voice\_session\_id} \longrightarrow \text{request\_id} \longrightarrow \text{execution\_id} \longrightarrow \text{step\_id} \longrightarrow \text{tool\_call\_id}$$
- **Duplicate Prevention**: Idempotency checks prevent duplicate event emissions or re-execution across reconnects.

---

## 4. Latency Stage Telemetry & Benchmarking

| Stage | Description | Isolated Target | Real Mic Target |
|---|---|---|---|
| `capture_finalization_ms` | Speech stop / key release to buffer lock | < 5 ms | < 30 ms |
| `vad_ms` | RMS energy framing and silence trimming | < 2 ms | < 15 ms |
| `queue_wait_ms` | Background worker queue scheduling | < 1 ms | < 5 ms |
| `asr_ms` | Acoustic decode duration | ~150-350 ms (Vosk) | ~300-800 ms (Vosk small) |
| **`router_match_ms`** | **Deterministic pattern matching** | **< 0.05 ms** | **< 0.1 ms** |
| `formatting_ms` | Speech cleanup & dictionary lookup | < 1 ms | < 5 ms |
| `tool_execution_ms` | Direct Win32 tool execution (`get_system_stats`, `focus_window`) | ~10-30 ms | ~15-40 ms |
| **`total_latency_ms`** | **Total end-to-end user-perceived latency** | **~180-380 ms** | **~450-950 ms** |

---

## 5. Tauri IPC Interface

### Commands

- `start_dictation(mode: "push_to_talk" | "toggle") -> Result<String, String>`
- `start_assistant(mode: "push_to_talk" | "toggle") -> Result<String, String>`
- `stop_dictation() -> Result<Option<String>, String>`
- `cancel_dictation() -> Result<(), String>`
- `get_voice_state() -> Result<VoiceState, String>`
- `get_dictionary() -> Result<Vec<String>, String>`
- `add_dictionary_term(term: String) -> Result<(), String>`
- `remove_dictionary_term(term: String) -> Result<(), String>`
- `get_language_profile() -> Result<LanguageProfile, String>`
- `update_language_profile(profile: LanguageProfile) -> Result<(), String>`

### Events (`voice:event`)

- `RecordingStarted { session_id, mode, session_type }`
- `AudioLevel { session_id, db, level }`
- `PartialTranscript { session_id, partial }`
- `TranscriptionReady { session_id, transcript, engine, duration_sec }`
- `DictationInserted { session_id, inserted_text, method, metrics }`
- `AssistantActionStarted { session_id, action_text, is_deterministic }`
- `AssistantActionCompleted { session_id, action_text, result_summary, duration_ms }`
- `Cancelled { session_id, reason }`
- `Error { session_id, error }`
