//! Activity Domain Types for Frontend Projections

export type ActivitySeverity = 'info' | 'success' | 'warning' | 'error' | 'critical';

export type ActivityStatus =
  | 'started'
  | 'progress'
  | 'completed'
  | 'failed'
  | 'waiting_approval'
  | 'cancelled'
  | 'idle';

export type ActivitySource = 'dex_execution' | 'dex_voice' | 'system';

export interface ActivityCorrelation {
  execution_id?: string;
  step_id?: string;
  tool_call_id?: string;
  session_id?: string;
}

export interface ActivityItem {
  id: string;
  timestamp_ms: number;
  source: ActivitySource;
  title: string;
  summary: string;
  severity: ActivitySeverity;
  status: ActivityStatus;
  correlation: ActivityCorrelation;
  occurrences: number;
}
