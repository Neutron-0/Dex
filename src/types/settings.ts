export interface AppSettings {
  provider: string;
  model: string;
  api_key: string;
  base_url: string;
  persona: string;
  auto_start: boolean;
  voice_language: string;
  hotkey: string;
  voice_hotkey: string;
}

export interface WindowInfo {
  title: string;
  hwnd: number;
  minimized: boolean;
}

export interface SystemStats {
  cpu_usage_pct: number;
  memory_used_mb: number;
  memory_total_mb: number;
  battery_pct?: number | null;
  is_charging?: boolean | null;
  cpu_temp_c?: number | null;
}
