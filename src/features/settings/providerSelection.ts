import type { AppSettings, ProviderConfig } from '../../types/settings';
import { PROVIDER_PRESETS } from './providerPresets';

/** Look up a provider snapshot, matching the provider id case-insensitively. */
function snapshotFor(
  providers: Record<string, ProviderConfig> | undefined,
  provider: string,
): ProviderConfig | undefined {
  if (!providers) return undefined;
  const direct = providers[provider];
  if (direct) return direct;
  const key = Object.keys(providers).find((k) => k.toLowerCase() === provider.toLowerCase());
  return key ? providers[key] : undefined;
}

/**
 * Build the next settings state after switching the active provider.
 *
 * Two rules matter here:
 *  1. The "a key is stored" flag belongs to the selected provider, not to
 *     the provider that was active a moment ago.
 *  2. The snapshot of the provider we are leaving keeps its own flag, so
 *     switching back and forth never misreports whether a key exists.
 *
 * The real credential never travels between providers: the backend masks
 * stored keys and re-resolves the active key per provider on save.
 */
export function applyProviderSelection(settings: AppSettings, newProvider: string): AppSettings {
  const currentProviders = { ...(settings.providers || {}) };

  currentProviders[settings.provider] = {
    api_key: settings.api_key,
    base_url: settings.base_url,
    default_model: settings.model,
    script_model: settings.script_model || '',
    vision_model: settings.vision_model || '',
    research_model: settings.research_model || '',
    fast_model: settings.fast_model || '',
    transcription_model: settings.transcription_model || '',
    tts_model: settings.tts_model || '',
    embedding_model: settings.embedding_model || '',
    has_api_key: settings.has_api_key,
  };

  const nextPreset = PROVIDER_PRESETS[newProvider];
  const savedForNext = snapshotFor(currentProviders, newProvider);
  // 'compound-mini' was a deprecated placeholder slug: treat a saved
  // snapshot carrying it as "no selection" instead of resurrecting it.
  const cleanSaved = (v?: string) =>
    v && v !== 'compound-mini' && v !== 'groq/compound-mini' && v !== 'openrouter/auto' && v !== 'auto'
      ? v
      : '';

  return {
    ...settings,
    provider: newProvider,
    api_key: savedForNext?.api_key !== undefined ? savedForNext.api_key : '',
    has_api_key: savedForNext?.has_api_key ?? false,
    base_url: savedForNext?.base_url || nextPreset?.defaultBaseUrl || '',
    model: cleanSaved(savedForNext?.default_model) || nextPreset?.defaultModel || '',
    script_model: cleanSaved(savedForNext?.script_model) || '',
    vision_model: cleanSaved(savedForNext?.vision_model) || '',
    research_model: cleanSaved(savedForNext?.research_model) || '',
    fast_model: savedForNext?.fast_model || '',
    transcription_model: savedForNext?.transcription_model || '',
    tts_model: savedForNext?.tts_model || '',
    embedding_model: savedForNext?.embedding_model || '',
    providers: currentProviders,
  };
}
