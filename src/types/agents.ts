//! External Agent Awareness Types for Frontend Projections

export type AgentType = 'cursor' | 'claude_code';

export type AgentState = 'unknown' | 'idle' | 'working' | 'waiting' | 'completed' | 'failed';

export type EvidenceSource = 'process' | 'log_file' | 'file_system' | 'hook';

export interface Evidence {
  source: EvidenceSource;
  observed_at: string;
  description: string;
  strength: number;
  expires_at?: string;
}

export interface AgentStatus {
  state: AgentState;
  confidence: number;
  last_evidence?: Evidence;
}

export interface AgentSession {
  id: string;
  agent_type: AgentType;
  workspace?: string;
  status: AgentStatus;
  task?: string;
  started_at: string;
  last_activity: string;
}

export interface AgentInstallation {
  agent_type: AgentType;
  is_installed: boolean;
  executable_path?: string;
  log_path?: string;
  version?: string;
}
