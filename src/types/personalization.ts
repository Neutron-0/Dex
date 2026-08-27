//! Personalization Domain Types for Frontend Projections

export interface AppStyleMapping {
  process_name: string;
  dev_case_mode: string; // camel_case, snake_case, kebab_case, pascal_case, normal
}

export interface PersonalizationProfile {
  app_mappings: AppStyleMapping[];
  default_casing: string;
  auto_minimize_hud_after_dictation: boolean;
  preferred_voice_tone: string;
  updated_at_utc: string;
}
