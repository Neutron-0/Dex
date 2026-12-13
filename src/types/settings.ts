export interface ProviderConfig {
  api_key: string;
  has_api_key?: boolean;
  base_url: string;
  default_model: string;
  script_model: string;
  vision_model: string;
  research_model: string;
  fast_model?: string;
  transcription_model?: string;
  tts_model?: string;
  embedding_model?: string;
}

export type ModelCapability =
  | 'chat'
  | 'reasoning'
  | 'tool_calling'
  | 'speech_to_text'
  | 'text_to_speech'
  | 'vision'
  | 'embedding';

export interface ModelInfo {
  id: string;
  name: string;
  context_length?: number | null;
  description?: string | null;
  /** Empty = unknown. Dex never guesses capabilities for a model. */
  capabilities?: ModelCapability[];
  owned_by?: string | null;
  created?: number | null;
}

export type ProviderValidationStatus =
  | 'not_configured'
  | 'authenticated'
  | 'invalid_key'
  | 'permission_denied'
  | 'rate_limited'
  | 'network_unavailable'
  | 'provider_unavailable'
  | 'privacy_blocked';

export interface ProviderValidationResult {
  status: ProviderValidationStatus;
  message: string;
  latency_ms: number;
  http_status?: number | null;
  models: ModelInfo[];
  provider: string;
  base_url: string;
}

export interface ModelTestResult {
  success: boolean;
  latency_ms: number;
  message: string;
}

export interface AppSettings {
  provider: string;
  model: string;
  script_model?: string;
  vision_model?: string;
  research_model?: string;
  fast_model?: string;
  transcription_model?: string;
  tts_model?: string;
  embedding_model?: string;
  api_key: string;
  has_api_key?: boolean;
  base_url: string;
  providers?: Record<string, ProviderConfig>;
  persona: string;
  auto_start: boolean;
  voice_language: string;
  hotkey: string;
  voice_hotkey: string;
  laya_enabled?: boolean;
  laya_endpoint?: string;
  laya_confidence_threshold?: number;
  /** Autonomy ceiling: 'tier0' | 'tier1' | 'tier2' (Tier 3/4 always gated). */
  max_autonomous_tier?: string;
  /** Plan-approval gate: approve the whole plan before the first planned step runs. */
  require_plan_approval?: boolean;
}

/** Scoped local-bridge tokens (goal = POST /api/goal only, read = GET /api/status only). */
export type BridgeTokenScope = 'goal' | 'read';

export interface BridgeTokenStatus {
  has_goal_token: boolean;
  has_read_token: boolean;
}

export interface LayaDecisionResult {
  intent: string;
  confidence: number;
  is_confident: boolean;
  source: string;
}

export interface WindowInfo {
  title: string;
  hwnd: number;
  minimized: boolean;
  process_name?: string;
  pid?: number;
}

export interface SystemStats {
  cpu_usage_pct: number;
  memory_used_mb: number;
  memory_total_mb: number;
  battery_pct?: number | null;
  is_charging?: boolean | null;
  cpu_temp_c?: number | null;
}
