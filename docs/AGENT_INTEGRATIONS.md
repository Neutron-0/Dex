# DEX — External Coding Agent Integrations (Phase 6)

> **Module Location**: `src-tauri/src/agents/`
> **Authoritative Specification**: Revision 3.8

---

## 1. Authority Boundary & Architecture

Dex is **never** authoritative over external coding agents (Cursor, Claude Code). Dex is authoritative only over its own internal observation: `DexObservedAgentState`.

```
[ External Agent (Cursor / Claude Code) ]
                   │
                   ▼
         [ AgentAdapter ]           (Gathers Evidence only)
                   │
                   ▼
       [ AgentStateResolver ]       (Pure, deterministic confidence scoring & expiry)
                   │
                   ▼
         [ AgentMonitor ]           (State transition milestone filter)
                   │
                   ▼
          [ ActivityBus ]           (Transport layer)
          ┌────────┴───────────────────────────┐
          ▼                                    ▼
  [ TimelineStore ]                    [ AttentionPolicy ]
  (Chronological record)               (Calm ambient presentation)
```

> [!IMPORTANT]
> **External agents NEVER enter the Dex Execution Engine.**  
> They do not create execution graph nodes, planner steps, tool calls, or execution history entries.

---

## 2. Minimal Data Contract & Privacy Guarantees

Adapters operate under strict minimal observation contracts:

| Dimension | Allowed / Collected | Strictly Prohibited |
|---|---|---|
| **Processes** | Declared executable names (`Cursor.exe`, `claude.exe`) | Arbitrary process scanning |
| **Logs** | Declared log paths (`%APPDATA%/Cursor/logs`, `~/.claude/logs`) | Arbitrary filesystem scanning |
| **Incremental Reads** | Incremental `LogTailer` (max 64KB per poll) | Full log re-reads |
| **Retained Data** | State markers, timestamps, confidence | Full user prompts, full diffs, source code, clipboard, screenshots |

---

## 3. Supported Agent Adapters

### 1. `CursorAdapter` (`src-tauri/src/agents/cursor.rs`)
- **Process Detection**: Checks for active `Cursor.exe` / `cursor`.
- **Log Markers**: Tails `%APPDATA%\Cursor\logs` for `generating`, `tool_call`, `waiting_for_user`, `task_completed`, and `error`.
- **Polling Interval**: 3 seconds.

### 2. `ClaudeCodeAdapter` (`src-tauri/src/agents/claude.rs`)
- **Process Detection**: Checks for active `claude.exe` or `claude-code` Node process.
- **Log Markers**: Tails `~/.claude/logs` for `running tool`, `thinking`, `waiting for user`, `task completed`, and `error`.
- **Polling Interval**: 3 seconds.

---

## 4. Evidence-Based Confidence Scoring (`src-tauri/src/agents/resolver.rs`)

`AgentStateResolver` deterministically interprets active (unexpired) evidence:

| Evidence Type | Resolved State | Confidence Level | Expiration Window |
|---|---|---|---|
| Task completion log marker | `AgentState::Completed` | **90%** | 20 seconds |
| Waiting for user input / permission | `AgentState::Waiting` | **85%** | 15 seconds |
| Active tool execution / generation | `AgentState::Working` | **75% – 80%** | 8 seconds |
| Execution error marker | `AgentState::Failed` | **80%** | 15 seconds |
| Process running alone (no log marker) | `AgentState::Working` | **35% – 40%** | 10 seconds |
| No unexpired evidence | `AgentState::Idle` | **0%** | Instantaneous |

---

## 5. Milestone Transition Filtering

To prevent UI event firehoses, `AgentMonitor` only emits Activity on state changes:
- `Idle` $\rightarrow$ `Working`: 1 Activity (`"Cursor Active"`, Info).
- `Working` $\rightarrow$ `Waiting`: 1 Activity (`"Cursor Needs Input"`, Warning).
- `Working` $\rightarrow$ `Completed`: 1 Activity (`"Cursor Completed"`, Success).
- `Working` $\rightarrow$ `Failed`: 1 Activity (`"Cursor Error"`, Error).
- `Working` $\rightarrow$ `Working` / `Idle` $\rightarrow$ `Idle`: **Suppressed** (0 activities).
