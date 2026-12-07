export interface ProviderConfig {
  api_key: string;
  base_url: string;
  default_model: string;
  script_model: string;
  vision_model: string;
  research_model: string;
}

export interface ModelInfo {
  id: string;
  name: string;
  context_length?: number | null;
  description?: string | null;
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
  api_key: string;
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
