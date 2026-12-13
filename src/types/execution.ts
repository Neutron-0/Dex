// Strongly Typed Execution Domain & Event Schema
// Matches src-tauri/src/engine/state.rs and src-tauri/src/engine/events.rs

// ─── Status Enums ────────────────────────────────────────────────
export type ExecutionStatus =
  | 'idle'
  | 'received'
  | 'understanding'
  | 'planning'
  | 'executing'
  | 'waiting_approval'
  | 'observing'
  | 'deciding'
  | 'verifying'
  | 'recovering'
  | 'replanning'
  | 'paused'
  | 'completed'
  | 'failed'
  | 'cancelled';

export type StepStatus =
  | 'pending'
  | 'waiting_approval'
  | 'executing'
  | 'success'
  | 'failed'
  | 'skipped'
  | 'cancelled';

// ─── Dependency Model ────────────────────────────────────────────
export type DependencyType =
  | 'control_flow'
  | { data_flow: { output_key: string; input_arg: string } };

export interface ExecutionDependency {
  prerequisite_step_id: string;
  dependency_type: DependencyType;
}

// ─── Step Model ──────────────────────────────────────────────────
export interface ExecutionStep {
  id: string;
  step_number: number;
  plan_version: number;
  intent: string;
  thought: string;
  tool_name?: string | null;
  tool_arguments?: Record<string, unknown>;
  dependencies: ExecutionDependency[];
  observation_summary?: string | null;
  payload_ref?: string | null;
  status: StepStatus;
  requires_approval: boolean;
  started_at_ms?: number | null;
  completed_at_ms?: number | null;
  error?: string | null;
}

// ─── Plan Model ──────────────────────────────────────────────────
export interface ExecutionPlan {
  version: number;
  goal: string;
  steps: ExecutionStep[];
  created_at_ms: number;
  replan_reason?: string | null;
}

// ─── Execution Model ─────────────────────────────────────────────
export interface Execution {
  id: string;
  created_at_ms: number;
  updated_at_ms: number;
  goal: string;
  status: ExecutionStatus;
  current_plan?: ExecutionPlan | null;
  plan_history: ExecutionPlan[];
  steps: ExecutionStep[];
  active_step_id?: string | null;
  final_answer?: string | null;
  error?: string | null;
  /** Dry-run preview: nothing was dispatched. */
  dry_run?: boolean;
}

export interface ExecutionSummary {
  id: string;
  goal: string;
  status: ExecutionStatus;
  created_at_ms: number;
  duration_ms?: number | null;
  step_count: number;
  has_error: boolean;
  dry_run?: boolean;
}

// ─── Discriminated Event Union ───────────────────────────────────
// Each variant carries a `type` tag and a `payload` matching the Rust event enum.

export interface ExecutionStartedEvent {
  type: 'ExecutionStarted';
  payload: { execution_id: string; goal: string; timestamp_ms: number };
}

export interface PlanCreatedEvent {
  type: 'PlanCreated';
  payload: { execution_id: string; plan: ExecutionPlan; timestamp_ms: number };
}

export interface PlanUpdatedEvent {
  type: 'PlanUpdated';
  payload: { execution_id: string; plan: ExecutionPlan; reason: string; timestamp_ms: number };
}

export interface StepStartedEvent {
  type: 'StepStarted';
  payload: { execution_id: string; step_id: string; step_number: number; tool_name?: string | null; intent: string; timestamp_ms: number };
}

export interface ToolCalledEvent {
  type: 'ToolCalled';
  payload: { execution_id: string; step_id: string; tool_name: string; args_summary: string; timestamp_ms: number };
}

export interface ToolProgressEvent {
  type: 'ToolProgress';
  payload: { execution_id: string; step_id: string; message: string; progress_pct?: number | null; timestamp_ms: number };
}

export interface ToolCompletedEvent {
  type: 'ToolCompleted';
  payload: { execution_id: string; step_id: string; tool_name: string; observation_summary: string; payload_ref?: string | null; duration_ms: number; timestamp_ms: number };
}

export interface ObservationReceivedEvent {
  type: 'ObservationReceived';
  payload: { execution_id: string; step_id: string; observation: string; timestamp_ms: number };
}

export interface DecisionMadeEvent {
  type: 'DecisionMade';
  payload: { execution_id: string; thought: string; action: string; timestamp_ms: number };
}

export interface ApprovalRequestedEvent {
  type: 'ApprovalRequested';
  payload: { execution_id: string; step_id: string; tool_name: string; description: string; args_json: string; timestamp_ms: number };
}

export interface ApprovalResolvedEvent {
  type: 'ApprovalResolved';
  payload: { execution_id: string; step_id: string; approved: boolean; timestamp_ms: number };
}

export interface StepCompletedEvent {
  type: 'StepCompleted';
  payload: { execution_id: string; step_id: string; step_number: number; observation_summary?: string | null; timestamp_ms: number };
}

export interface StepFailedEvent {
  type: 'StepFailed';
  payload: { execution_id: string; step_id: string; step_number: number; error: string; timestamp_ms: number };
}

export interface ExecutionPausedEvent {
  type: 'ExecutionPaused';
  payload: { execution_id: string; timestamp_ms: number };
}

export interface ExecutionResumedEvent {
  type: 'ExecutionResumed';
  payload: { execution_id: string; timestamp_ms: number };
}

export interface ExecutionCompletedEvent {
  type: 'ExecutionCompleted';
  payload: { execution_id: string; final_answer: string; total_duration_ms: number; timestamp_ms: number };
}

export interface ExecutionFailedEvent {
  type: 'ExecutionFailed';
  payload: { execution_id: string; error: string; timestamp_ms: number };
}

export interface ExecutionCancelledEvent {
  type: 'ExecutionCancelled';
  payload: { execution_id: string; timestamp_ms: number };
}

export type ExecutionEvent =
  | ExecutionStartedEvent
  | PlanCreatedEvent
  | PlanUpdatedEvent
  | StepStartedEvent
  | ToolCalledEvent
  | ToolProgressEvent
  | ToolCompletedEvent
  | ObservationReceivedEvent
  | DecisionMadeEvent
  | ApprovalRequestedEvent
  | ApprovalResolvedEvent
  | StepCompletedEvent
  | StepFailedEvent
  | ExecutionPausedEvent
  | ExecutionResumedEvent
  | ExecutionCompletedEvent
  | ExecutionFailedEvent
  | ExecutionCancelledEvent;

// ─── Type Guards ─────────────────────────────────────────────────
export const isExecutionStarted = (e: ExecutionEvent): e is ExecutionStartedEvent => e.type === 'ExecutionStarted';
export const isPlanCreated = (e: ExecutionEvent): e is PlanCreatedEvent => e.type === 'PlanCreated';
export const isPlanUpdated = (e: ExecutionEvent): e is PlanUpdatedEvent => e.type === 'PlanUpdated';
export const isStepStarted = (e: ExecutionEvent): e is StepStartedEvent => e.type === 'StepStarted';
export const isToolCalled = (e: ExecutionEvent): e is ToolCalledEvent => e.type === 'ToolCalled';
export const isToolProgress = (e: ExecutionEvent): e is ToolProgressEvent => e.type === 'ToolProgress';
export const isToolCompleted = (e: ExecutionEvent): e is ToolCompletedEvent => e.type === 'ToolCompleted';
export const isObservationReceived = (e: ExecutionEvent): e is ObservationReceivedEvent => e.type === 'ObservationReceived';
export const isDecisionMade = (e: ExecutionEvent): e is DecisionMadeEvent => e.type === 'DecisionMade';
export const isApprovalRequested = (e: ExecutionEvent): e is ApprovalRequestedEvent => e.type === 'ApprovalRequested';
export const isApprovalResolved = (e: ExecutionEvent): e is ApprovalResolvedEvent => e.type === 'ApprovalResolved';
export const isStepCompleted = (e: ExecutionEvent): e is StepCompletedEvent => e.type === 'StepCompleted';
export const isStepFailed = (e: ExecutionEvent): e is StepFailedEvent => e.type === 'StepFailed';
export const isExecutionPaused = (e: ExecutionEvent): e is ExecutionPausedEvent => e.type === 'ExecutionPaused';
export const isExecutionResumed = (e: ExecutionEvent): e is ExecutionResumedEvent => e.type === 'ExecutionResumed';
export const isExecutionCompleted = (e: ExecutionEvent): e is ExecutionCompletedEvent => e.type === 'ExecutionCompleted';
export const isExecutionFailed = (e: ExecutionEvent): e is ExecutionFailedEvent => e.type === 'ExecutionFailed';
export const isExecutionCancelled = (e: ExecutionEvent): e is ExecutionCancelledEvent => e.type === 'ExecutionCancelled';
