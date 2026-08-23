// Strongly Typed Execution Domain & Event Schema
// Matches src-tauri/src/engine/state.rs and src-tauri/src/engine/events.rs

export type ExecutionStatus =
  | 'idle'
  | 'received'
  | 'understanding'
  | 'planning'
  | 'executing'
  | 'waiting_approval'
  | 'observing'
  | 'deciding'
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

export type DependencyType =
  | 'control_flow'
  | { data_flow: { output_key: string; input_arg: string } };

export interface ExecutionDependency {
  prerequisite_step_id: string;
  dependency_type: DependencyType;
}

export interface ExecutionStep {
  id: string;
  step_number: usize;
  plan_version: number;
  intent: string;
  thought: string;
  tool_name?: string | null;
  tool_arguments?: any;
  dependencies: ExecutionDependency[];
  observation_summary?: string | null;
  payload_ref?: string | null;
  status: StepStatus;
  requires_approval: boolean;
  started_at_ms?: number | null;
  completed_at_ms?: number | null;
  error?: string | null;
}

export type usize = number;

export interface ExecutionPlan {
  version: number;
  goal: string;
  steps: ExecutionStep[];
  created_at_ms: number;
  replan_reason?: string | null;
}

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
}

export interface ExecutionSummary {
  id: string;
  goal: string;
  status: ExecutionStatus;
  created_at_ms: number;
  duration_ms?: number | null;
  step_count: number;
  has_error: boolean;
}

// Strongly Typed Discriminated Union for Events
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
