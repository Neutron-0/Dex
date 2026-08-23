# DEX — System Architecture

## 1. Architectural Philosophy

Dex is built on a single core principle:

> **ONE EXECUTION ENGINE. MULTIPLE PROJECTIONS.**
>
> The Rust Execution Engine is the authoritative source of truth for all execution, planning, tool dispatch, and state transitions. The frontend (React / Zustand) is a reactive state projection layer that visualizes, explains, and interacts with this authoritative engine.

```text
                                  USER
                                   │
                    ┌──────────────┼──────────────┐
                    ▼              ▼              ▼
                  CHAT           VOICE         HOTKEY
                    │              │              │
                    └──────────────┼──────────────┘
                                   ▼
                       ┌───────────────────────┐
                       │ RUST EXECUTION RUNTIME│
                       │    (Authoritative)    │
                       └───────────┬───────────┘
                                   │
              ┌────────────────────┼────────────────────┐
              ▼                    ▼                    ▼
           PLANNER              EXECUTOR              TOOLS
      (Plan v1, v2...)       (Step Dispatch)    (System, Screen...)
              │                    │                    │
              └────────────────────┼────────────────────┘
                                   ▼
                       ┌───────────────────────┐
                       │   EXECUTION HISTORY   │
                       │ (Durable / Versioned) │
                       └───────────┬───────────┘
                                   │
                 ┌─────────────────┴─────────────────┐
                 ▼                                   ▼
         STRUCTURED EVENTS                   STREAMING DELTAS
        (`execution:event`)                 (`execution:stream`)
                 │                                   │
                 └─────────────────┬─────────────────┘
                                   ▼
                              TAURI 2 IPC
                                   │
                 ┌─────────────────┴─────────────────┐
                 │          ZUSTAND PROJECTIONS      │
                 ├─────────────────┬─────────────────┤
                 ▼                 ▼                 ▼
             CHAT VIEW        GRAPH VIEW          PET VIEW
         (Human Summary)  (React Flow Canvas)  (Wisp Vector)
```

---

## 2. Three Distinct Tiers of State

To ensure high performance and prevent global re-renders when a single node changes position or status, Dex separates state into three distinct tiers:

### A. Execution State (Authoritative in Rust)
Managed exclusively inside `src-tauri/src/engine/`.
* Active run lifecycle status (`Received`, `Planning`, `Executing`, `Completed`, etc.)
* Versioned execution plans (`Plan v1`, `Plan v2`)
* Step statuses (`Pending`, `Executing`, `Success`, `Failed`, `WaitingApproval`)
* Structured observations and tool output summaries
* In-memory payload store for large binary data (screenshots, HTML dumps)

### B. Graph Semantic State (Derived from Domain)
Derived automatically from execution plans and steps:
* Set of nodes corresponding to input goals, plan steps, tools, observations, and final results
* Semantic edges representing control-flow dependencies, data-flow piping, and replanning triggers
* Plan version grouping

### C. Graph Presentation State (Owned by React)
Managed in `src/stores/graphStore.ts` by the frontend:
* Node $(x, y)$ positions (calculated via Dagre layout)
* Canvas viewport, pan, and zoom levels
* Selected node ID and Inspector drawer open/closed state
* Hover states and animation flags

---

## 3. Execution Lifecycle & State Transitions

An execution run adheres to a strict state machine:

```text
               ┌──────────┐
               │   IDLE   │
               └────┬─────┘
                    │ User Intent Received
                    ▼
               ┌──────────┐
               │ RECEIVED │
               └────┬─────┘
                    │ Parse Intent & Context
                    ▼
            ┌───────────────┐
            │ UNDERSTANDING │
            └───────┬───────┘
                    │ Formulate Plan / Re-evaluate
                    ▼
              ┌───────────┐
              │ PLANNING  │
              └─────┬─────┘
                    │ Initial Plan Created (Steps & Dependencies)
                    ▼
             ┌─────────────┐     Requires User Approval
             │  EXECUTING  ├────────────────────────────────┐
             └──────┬──────┘                                │
                    │                                       ▼
                    │                             ┌──────────────────┐
                    │                             │ WAITING_APPROVAL │
                    │                             └─────────┬────────┘
                    │                                       │ User Approved / Rejected
                    ▼                                       │
             ┌─────────────┐                                │
             │  OBSERVING  │◄───────────────────────────────┘
             └──────┬──────┘
                    │ Tool Execution Output Received
                    ▼
              ┌───────────┐
              │ DECIDING  │
              └─────┬─────┘
                    │
         ┌──────────┼──────────────────────┐
         │          │                      │
   [Next Step]  [Replanning]        [Error Occurred]
         │          │                      │
         │          ▼                      ▼
         │    ┌───────────┐         ┌─────────────┐
         │    │ REPLANNING│         │   FAILED    │
         │    └─────┬─────┘         └─────────────┘
         │          │                      ▲
         │          └──────► [Retry] ──────┤
         ▼                                 │
   ┌───────────┐                    [User Cancel]
   │ COMPLETED │                           │
   └───────────┘                    ┌─────────────┐
                                    │  CANCELLED  │
                                    └─────────────┘
```

---

## 4. Planner vs. Executor Separation

The execution runtime explicitly separates planning from execution:

1. **Planner (`src-tauri/src/engine/planner.rs`)**:
   - Analyzes the goal and generates an `ExecutionPlan`.
   - Assigns step IDs, dependency links, tool names, and argument schemas.
   - When a step fails, the Planner evaluates whether to trigger a dynamic replan (producing `Plan v2` with alternative or recovery steps).
2. **Executor (`src-tauri/src/engine/executor.rs`)**:
   - Executes individual steps asynchronously.
   - Dispatches tool invocations via the `ToolRegistry`.
   - Enforces approval gates for sensitive actions.
   - Emits granular `ExecutionEvent`s at every milestone.
3. **Execution Runtime (`src-tauri/src/engine/runtime.rs`)**:
   - Master coordinator that orchestrates the execution loop, manages pause/resume/cancellation, and maintains the durable `ExecutionHistory`.

---

## 5. Event Demux & Reactive UI Projections

When an `ExecutionEvent` is broadcast by the Rust backend over Tauri IPC:

1. **`src/App.tsx`** catches the event from `tauriService.onExecutionEvent`.
2. The event is simultaneously passed to all four reactive Zustand stores:
   - **`useExecutionStore`**: Updates current run state, step statuses, and active step pointer.
   - **`useChatStore`**: Appends or updates message cards and step accordions in the chat transcript.
   - **`useGraphStore`**: Updates React Flow node statuses (spinners, success checks, duration chips) and highlights active edges.
   - **`usePetStore`**: Shifts character mood (`Thinking` on planning $\rightarrow$ `Working` on tool execution $\rightarrow$ `Happy` on completion $\rightarrow$ `Error` on failure).

This guarantees that all UI components remain 100% synchronized with the engine without maintaining competing state machines.
