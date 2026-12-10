//! Onboarding & Provider Health Domain Types for Frontend Projections

export interface OnboardingStatus {
  is_completed: boolean;
  completed_at?: string;
  current_step: number;
  default_provider: string;
}

export type ProviderHealth =
  | { status: 'ready' }
  | { status: 'degraded'; detail: string }
  | { status: 'unavailable'; detail: string }
  | { status: 'not_configured' };

export interface ProviderDescriptor {
  id: string;
  name: string;
  health: ProviderHealth;
  is_local: boolean;
  models: string[];
}

export interface EffectiveCapabilities {
  dictation_available: boolean;
  voice_assistant_available: boolean;
  local_planning_available: boolean;
  cloud_planning_available: boolean;
  agent_monitoring_available: boolean;
  screen_tools_available: boolean;
  offline_guaranteed: boolean;
}

export interface EnvironmentReport {
  audio_device_available: boolean;
  audio_device_name?: string;
  hotkeys_registered: boolean;
  vosk_model_ready: boolean;
  vosk_model_path?: string;
  providers: ProviderDescriptor[];
  effective_capabilities: EffectiveCapabilities;
  cursor_detected: boolean;
  claude_detected: boolean;
}

export type PreflightStatus = 'ok' | 'warn' | 'fail';

export interface PreflightCheck {
  id: string;
  label: string;
  status: PreflightStatus;
  detail: string;
  advice?: string;
}

export interface PreflightReport {
  status: PreflightStatus;
  checks: PreflightCheck[];
  generated_at: string;
}
