# DEX — Context Engine, Multi-Modal Window Grounding & Personalization (Phase 8)

> **Specification**: Revision 3.8  
> **Module Locations**: `src-tauri/src/context/`, `src-tauri/src/personalization/`  
> **Status**: `IMPLEMENTED + VERIFIED`

---

## 1. Context Engine Architecture & Principles

The **Context Engine** is the subsystem responsible for gathering desktop ground truth (foreground application, active window title, workspace directory, git branch) without becoming intrusive or compromising user privacy.

```
[ User Interaction / Voice Command / Dictation ]
                        │
                        ▼
            [ ContextRequest(PurposeTag) ]
                        │
                        ▼
                 [ PrivacyGate ]
      (Checks ForegroundApp & Workspace permissions)
                        │
       ┌────────────────┴────────────────┐
       ▼ (Permitted)                     ▼ (Denied)
[ Win32 Context Collector ]       [ Redacted / None ]
(GetForegroundWindow, Git root)
       │
       ▼
[ ContextSnapshot (TTL: 5-10s) ] ◄── [ Cached Invalidation ]
       │
       ├──► [ Dictation Formatter ] (Context-Aware Dev Casing)
       ├──► [ Execution Planner ] (Window & Workspace Grounding)
       └──► [ Context Inspector UI ] (Live User Visibility)
```

---

## 2. Key Components

### 2.1. `ContextSnapshot` & Freshness Model
- `id`: Unique identifier for each snapshot evaluation.
- `foreground_app`: Process name (e.g. `code.exe`), process ID, and window title.
- `workspace`: Root path, project name, git branch, and repository detection.
- `captured_at_utc`: ISO 8601 timestamp.
- `ttl_seconds`: Expiration duration (default $5$ seconds). Stale snapshots are never reused.

### 2.2. Win32 Context Collector (`src-tauri/src/context/collector.rs`)
- Native Win32 window APIs: `GetForegroundWindow()`, `GetWindowTextW()`, `GetWindowThreadProcessId()`.
- Upward directory traversal for `.git`, `Cargo.toml`, `package.json` to detect active workspace root.
- Strict Privacy Filtering: If `allow_window_inspection` is false, `foreground_app` and `window_title` are omitted. If `allow_workspace_inspection` is false, `workspace` is omitted.

### 2.3. Personalization & Declarative App Casing (`src-tauri/src/personalization/`)
- `PersonalizationManager` stores user preferences in `%APPDATA%/Dex/personalization.json`.
- `AppStyleMapping`: Maps applications to target casing styles:
  - `code.exe` / `cursor.exe` $\rightarrow$ `camel_case`
  - `windowsterminal.exe` / `powershell.exe` / `cmd.exe` $\rightarrow$ `snake_case`
  - `slack.exe` / `chrome.exe` $\rightarrow$ `normal`
- `DictationFormatter::format_with_context`: Resolves `DevCaseMode::Auto` at runtime using the active foreground application.

---

## 3. Tool & IPC Commands

### Native Tool in `ToolRegistry`
- `get_active_context`: Inspects active foreground window, current application, and workspace directory for tool/plan grounding.

### Tauri IPC Commands
- `get_context_snapshot`: Retrieves the current cached or fresh context snapshot.
- `invalidate_context`: Forces cache invalidation on window focus transitions.
- `get_personalization_profile`: Retrieves the user's personalization profile.
- `update_personalization_profile`: Saves updated preferences.
- `set_app_style_mapping`: Configures app-specific formatting mappings.
