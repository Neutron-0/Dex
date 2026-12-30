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
  /** Dictation trigger mode: 'hold' (hold-to-talk) or 'toggle' (tap-to-toggle). */
  dictation_trigger_mode?: 'hold' | 'toggle' | string;
  /** Global shortcut for pasting the last dictation. */
  paste_last_hotkey?: string;
  /** Global shortcut for Command Mode (select text -> speak -> replace). */
  command_mode_hotkey?: string;
  /** Selected Parakeet model ('parakeet_unified_en' | 'parakeet_v3'). */
  parakeet_model?: string;
  /** Idle unload timeout in seconds for warm Parakeet model (0 = keep warm). */
  parakeet_idle_unload_secs?: number;
  /** Optional Layer 3 Holo Polish rewrite (off by default). */
  dictation_polish_enabled?: boolean;
  /** Hard deadline in ms for Layer 3 Polish. */
  dictation_polish_timeout_ms?: number;
  /** Dictation history retention ('off' | 'day' | 'week' | 'month' | 'forever'). */
  dictation_history_retention?: 'off' | 'day' | 'week' | 'month' | 'forever' | string;
}

export interface HotkeyConflict {
  hotkey: string;
  actions: string[];
  severity: 'error' | 'warning';
  message: string;
}

export interface McpToolSpec {
  server_name: string;
  name: string;
  description: string;
  input_schema?: Record<string, unknown>;
}

export interface DetectedLocalPaths {
  llama_binary_path: string | null;
  llama_model_path: string | null;
  llama_mmproj_path: string | null;
  vosk_model_path: string | null;
  models_root_dir: string;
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
