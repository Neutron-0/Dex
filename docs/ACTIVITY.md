# DEX — Activity Subsystem (Phase 5)

> **Module Location**: `src-tauri/src/activity/`
> **Authoritative Specification**: Revision 3.8

---

## 1. Architectural Pipeline

The Activity subsystem normalizes internal technical execution events into human-understandable milestones while protecting the UI from event firehoses:

```
[ Authoritative Subsystem Events ]
               │
               ▼
     [ ActivityNormalizer ]      (Pure, deterministic mapping)
               │
               ▼
    [ ActivityDeduplicator ]     (Sliding-window duplicate suppression & count aggregation)
               │
               ▼
        [ ActivityBus ]          (Dumb broadcast transport)
        ┌──────┴───────────────────────────┐
        ▼                                  ▼
[ TimelineStore ]                  [ AttentionPolicy ]
(Bounded Circular Buffer)          (Interruption Evaluation)
        │                                  │
        ▼                                  ▼
[ React Timeline Projection ]      [ Pet & Notification Projections ]
```

---

## 2. Activity Vocabulary & Normalization Rules

Intermediate progress ticks, token streams, ASR partials, VAD frames, and polling heartbeats produce `None` and are **never** surfaced as activities.

| Originating Event | Normalized Title | Status | Severity |
|---|---|---|---|
| `ExecutionStarted { goal }` | `"Task Started: <goal>"` | `Started` | `Info` |
| `ExecutionCompleted { final_answer }` | `"Task Completed"` | `Completed` | `Success` |
| `ExecutionFailed { error }` | `"Task Failed"` | `Failed` | `Error` |
| `ApprovalRequested { tool_name, description }` | `"Approval Required: <tool_name>"` | `WaitingApproval` | `Warning` |
| `ExecutionCancelled` | `"Task Cancelled"` | `Cancelled` | `Info` |
| `ToolCompleted { tool_name, observation }` (Milestone: screenshot, file write, focus) | `"Milestone: <tool_name>"` | `Progress` | `Info` |
| `StepStarted`, `PlanCreated`, `ToolProgress` | *Suppressed* (No activity) | — | — |

---

## 3. Deduplication & Coalescing (`src-tauri/src/activity/deduplicator.rs`)

- **Sliding Time Window**: 3000 ms default window.
- **Occurrence Aggregation**: If an identical event arrives within the window, the deduplicator increments `occurrences` count (`x2`, `x3`, etc.) and suppresses duplicate broadcast.
- **50 Repeated Internal Events** $\longrightarrow$ **1 Normalized Milestone Activity** with aggregated occurrence metadata.

---

## 4. Bounded Timeline Store (`src-tauri/src/activity/timeline.rs`)

- **Bounded Capacity**: Circular buffer capped at 500 items in memory (200 in frontend).
- **Graceful Persistence**: Automatically writes snapshot to `%APPDATA%/Dex/timeline.json`. Failure to write to disk gracefully falls back to memory without failing execution.
- **Correlation Tracing**: Every activity records originating correlation IDs:
  $$\text{activity\_id} \longrightarrow \text{execution\_id} \longrightarrow \text{step\_id} \longrightarrow \text{tool\_call\_id}$$
