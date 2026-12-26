export interface McpServerConfig {
  name: string;
  command: string;
  args: string[];
  enabled: boolean;
}

export interface AppSettings {
  llama_binary_path: string;
  llama_model_path: string;
  llama_mmproj_path: string;
  llama_port: number;
  llama_ctx_size: number;
  llama_gpu_layers: number;
  model: string;
  base_url: string;
  persona: string;
  auto_start: boolean;
  voice_language: string;
  hotkey: string;
  voice_hotkey: string;
  wake_word_enabled?: boolean;
  wake_word_muted?: boolean;
  wake_word_mute_hotkey?: string;
  /** Autonomy ceiling: 'tier0' | 'tier1' | 'tier2' (Tier 3/4 always gated). */
  max_autonomous_tier?: string;
  /** Plan-approval gate: approve the whole plan before the first planned step runs. */
  require_plan_approval?: boolean;
  telegram_bot_token?: string;
  has_telegram_token?: boolean;
  telegram_chat_id?: string;
  mcp_servers?: McpServerConfig[];
}

/** Scoped local-bridge tokens (goal = POST /api/goal only, read = GET /api/status only). */
export type BridgeTokenScope = 'goal' | 'read';

export interface BridgeTokenStatus {
  has_goal_token: boolean;
  has_read_token: boolean;
}

export interface WindowInfo {
  title: string;
  hwnd: number;
  minimized: boolean;
  process_name: string;
  pid: number;
}

export interface SystemStats {
  cpu_usage_pct: number;
  memory_used_mb: number;
  memory_total_mb: number;
  battery_pct?: number;
  is_charging?: boolean;
  cpu_temp_c?: number;
}
