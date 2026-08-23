//! Attention Domain Types for Frontend Projections

export type DexAttentionState = 'idle' | 'listening' | 'executing' | 'waiting_for_approval' | 'error';

export type AttentionMode = 'normal' | 'focused' | 'silent' | 'do_not_disturb';

export type AttentionDecision =
  | { type: 'NoAction' }
  | { type: 'ActivityOnly' }
  | { type: 'PetReaction'; expression: string }
  | { type: 'SpeechBubble'; text: string }
  | { type: 'Notification'; title: string; message: string }
  | { type: 'Sound'; sound_id: string }
  | { type: 'UrgentNotification'; title: string; message: string };

export interface DecisionExplanation {
  activity_id: string;
  chosen_action: AttentionDecision;
  reason: string;
  mode_applied: AttentionMode;
  cooldown_active: boolean;
  timestamp_ms: number;
}

export interface DiagnosticSnapshot {
  total_activities_processed: number;
  total_notifications_suppressed: number;
  current_state: DexAttentionState;
  current_mode: AttentionMode;
  recent_decisions: DecisionExplanation[];
}
