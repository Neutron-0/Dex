# DEX — IPC & Event Schema Reference

## Overview

Dex communicates between the React frontend and the Rust backend via Tauri 2.0 Inter-Process Communication (IPC):
* **Invocable Commands**: Request-response async calls from React to Rust.
* **Event Streams**: Asynchronous real-time broadcasts from Rust to React.

---

## 1. Invocable Commands

All commands are defined in `src-tauri/src/commands/` and registered in `src-tauri/src/lib.rs`.

| Command | Arguments | Return Type | Description |
| :--- | :--- | :--- | :--- |
| `start_execution` | `{ goal: string }` | `string` (Execution ID) | Initiates a new autonomous execution run for the given goal. |
| `cancel_execution` | `{ executionId: string }` | `void` | Cancels an active execution run. |
| `approve_step` | `{ executionId: string, stepId: string, approved: boolean }` | `void` | Authorizes or rejects a step waiting at an approval gate. |
| `get_execution` | `{ executionId: string }` | `Execution \| null` | Retrieves the full execution state and steps for a specific ID. |
| `get_execution_history` | `{ limit?: number }` | `ExecutionSummary[]` | Retrieves historical summaries of past executions. |
| `get_payload` | `{ executionId: string, payloadKey: string }` | `any` | Fetches large binary or text payloads (e.g. screenshots). |
| `get_app_settings` | `none` | `AppSettings` | Loads persisted application settings. |
| `save_app_settings` | `{ settings: AppSettings }` | `void` | Persists modified application settings. |
| `get_system_stats` | `none` | `SystemStats` | Queries live Win32 CPU, RAM, and battery metrics. |
| `list_desktop_windows` | `none` | `WindowInfo[]` | Enumerates visible top-level application windows. |

---

## 2. Event Stream: `execution:event`

Broadcasts strongly typed, discriminated `ExecutionEvent` payloads from the Rust `ExecutionRuntime` to the frontend.

### Schema (`src/types/execution.ts`)

```typescript
export type ExecutionEvent =
  | { type: 'ExecutionStarted'; payload: { execution_id: string; goal: string; timestamp_ms: number } }
  | { type: 'PlanCreated'; payload: { execution_id: string; plan: ExecutionPlan; timestamp_ms: number } }
  | { type: 'PlanUpdated'; payload: { execution_id: string; plan: ExecutionPlan; reason: string; timestamp_ms: number } }
  | { type: 'StepStarted'; payload: { execution_id: string; step_id: string; step_number: number; tool_name?: string | null; intent: string; timestamp_ms: number } }
  | { type: 'ToolCalled'; payload: { execution_id: string; step_id: string; tool_name: string; args_summary: string; timestamp_ms: number } }
  | { type: 'ToolProgress'; payload: { execution_id: string; step_id: string; message: string; progress_pct?: number | null; timestamp_ms: number } }
  | { type: 'ToolCompleted'; payload: { execution_id: string; step_id: string; tool_name: string; observation_summary: string; payload_ref?: string | null; duration_ms: number; timestamp_ms: number } }
  | { type: 'ObservationReceived'; payload: { execution_id: string; step_id: string; observation: string; timestamp_ms: number } }
  | { type: 'DecisionMade'; payload: { execution_id: string; thought: string; action: string; timestamp_ms: number } }
  | { type: 'ApprovalRequested'; payload: { execution_id: string; step_id: string; tool_name: string; description: string; args_json: string; timestamp_ms: number } }
  | { type: 'ApprovalResolved'; payload: { execution_id: string; step_id: string; approved: boolean; timestamp_ms: number } }
  | { type: 'StepCompleted'; payload: { execution_id: string; step_id: string; step_number: number; observation_summary?: string | null; timestamp_ms: number } }
  | { type: 'StepFailed'; payload: { execution_id: string; step_id: string; step_number: number; error: string; timestamp_ms: number } }
  | { type: 'ExecutionPaused'; payload: { execution_id: string; timestamp_ms: number } }
  | { type: 'ExecutionResumed'; payload: { execution_id: string; timestamp_ms: number } }
  | { type: 'ExecutionCompleted'; payload: { execution_id: string; final_answer: string; total_duration_ms: number; timestamp_ms: number } }
  | { type: 'ExecutionFailed'; payload: { execution_id: string; error: string; timestamp_ms: number } }
  | { type: 'ExecutionCancelled'; payload: { execution_id: string; timestamp_ms: number } };
```
