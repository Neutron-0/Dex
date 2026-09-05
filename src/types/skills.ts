export interface SkillDefinition {
  id: string;
  name: string;
  description: string;
  triggers: string[];
  script_path: string;
  script_type: 'powershell' | 'batch' | 'bash';
  created_by: 'preset' | 'self_engineered' | 'user';
  created_at_ms: number;
  last_executed_ms: number | null;
  execution_count: number;
  is_favorite: boolean;
}

export interface SkillExecutionResult {
  skill_id: string;
  success: boolean;
  exit_code: number;
  stdout: string;
  stderr: string;
  duration_ms: number;
}
