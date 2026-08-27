//! Domain Types for Proactive Assistance & Pet Presence

export type SuggestionSource = 'timeline' | 'coding_agent' | 'execution' | 'context_engine' | 'system';
export type SuggestionUrgency = 'low' | 'medium' | 'high';

export interface ProactiveSuggestion {
  id: string;
  title: string;
  description: string;
  source: SuggestionSource;
  action_goal?: string;
  urgency: SuggestionUrgency;
  created_at_utc: string;
  ttl_seconds: number;
}

export interface PetPresenceState {
  mood: string;
  speech_bubble?: string;
  last_reaction_utc: string;
}
