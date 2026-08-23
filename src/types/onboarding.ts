//! Onboarding Domain Types for Frontend Projections

export interface OnboardingStatus {
  is_completed: boolean;
  completed_at?: string;
  current_step: number;
  default_provider: string;
}

export interface EnvironmentReport {
  audio_device_available: boolean;
  audio_device_name?: string;
  hotkeys_registered: boolean;
  vosk_model_ready: boolean;
  vosk_model_path?: string;
  active_provider: string;
  provider_ready: boolean;
  cursor_detected: boolean;
  claude_detected: boolean;
}
