//! Privacy Domain Types for Frontend Projections

export type SignalType =
  | 'audio_capture'
  | 'screen_capture'
  | 'window_inspection'
  | 'agent_observation'
  | 'cloud_provider_egress'
  | 'telemetry';

export type PurposeTag =
  | 'dictation'
  | 'direct_tool'
  | 'agent_observation'
  | 'planning'
  | 'diagnostics'
  | 'user_prompt';

export interface PrivacyPolicy {
  allow_audio_capture: boolean;
  allow_screen_capture: boolean;
  allow_window_inspection: boolean;
  allow_agent_observation: boolean;
  allow_cloud_egress: boolean;
  allow_telemetry: boolean;
  local_only_mode: boolean;
  retention_days: number;
}
