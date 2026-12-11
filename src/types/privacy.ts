//! Privacy Domain Types for Frontend Projections

export type SignalType =
  | 'audio_capture'
  | 'screen_capture'
  | 'foreground_app'
  | 'window_title'
  | 'selected_text'
  | 'clipboard_read'
  | 'workspace_inspection'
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

export type DataSensitivity = 'public' | 'internal' | 'confidential' | 'restricted' | 'secret';

export interface PrivacyPolicy {
  allow_audio_capture: boolean;
  allow_screen_capture: boolean;
  allow_window_inspection: boolean;
  allow_clipboard_read: boolean;
  allow_selected_text: boolean;
  allow_workspace_inspection: boolean;
  allow_agent_observation: boolean;
  allow_cloud_egress: boolean;
  allow_telemetry: boolean;
  allow_bridge_actuation?: boolean;
  local_only_mode: boolean;
  max_egress_sensitivity: DataSensitivity;
  retention_days: number;
}

export interface FeatureFlags {
  voice_enabled: boolean;
  hands_free_enabled: boolean;
  agent_monitoring_enabled: boolean;
  attention_enabled: boolean;
  timeline_enabled: boolean;
  cloud_fallback_enabled: boolean;
}

export interface ResolvedCapabilities {
  voice_active: boolean;
  hands_free_active: boolean;
  agent_monitoring_active: boolean;
  timeline_active: boolean;
  attention_active: boolean;
  cloud_fallback_active: boolean;
  screen_tools_active: boolean;
  offline_mode_enforced: boolean;
}
