//! Personalization Store — Reactive Frontend Projection of PersonalizationManager

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { PersonalizationProfile } from '../types/personalization';

interface PersonalizationStoreState {
  profile: PersonalizationProfile;
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchProfile: () => Promise<void>;
  updateProfile: (profile: Partial<PersonalizationProfile>) => Promise<void>;
  setAppMapping: (processName: string, devCaseMode: string) => Promise<void>;
  removeAppMapping: (processName: string) => Promise<void>;
}

const defaultProfile: PersonalizationProfile = {
  app_mappings: [
    { process_name: 'code.exe', dev_case_mode: 'camel_case' },
    { process_name: 'cursor.exe', dev_case_mode: 'camel_case' },
    { process_name: 'windowsterminal.exe', dev_case_mode: 'snake_case' },
    { process_name: 'powershell.exe', dev_case_mode: 'snake_case' },
    { process_name: 'cmd.exe', dev_case_mode: 'snake_case' },
    { process_name: 'slack.exe', dev_case_mode: 'normal' },
    { process_name: 'chrome.exe', dev_case_mode: 'normal' },
  ],
  default_casing: 'normal',
  auto_minimize_hud_after_dictation: true,
  preferred_voice_tone: 'calm',
  updated_at_utc: new Date().toISOString(),
};

export const usePersonalizationStore = create<PersonalizationStoreState>((set, get) => ({
  profile: defaultProfile,
  isLoading: false,
  error: null,

  fetchProfile: async () => {
    try {
      set({ isLoading: true });
      const profile = await safeInvoke<PersonalizationProfile>('get_personalization_profile');
      set({ profile, isLoading: false, error: null });
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  updateProfile: async (partial: Partial<PersonalizationProfile>) => {
    try {
      const updated = { ...get().profile, ...partial };
      set({ profile: updated });
      await safeInvoke('update_personalization_profile', { profile: updated });
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },

  setAppMapping: async (processName: string, devCaseMode: string) => {
    try {
      const current = get().profile;
      const filtered = current.app_mappings.filter((m) => m.process_name !== processName);
      filtered.push({ process_name: processName, dev_case_mode: devCaseMode });
      const updated = { ...current, app_mappings: filtered };
      set({ profile: updated });
      await safeInvoke('set_app_style_mapping', { processName, devCaseMode });
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },

  removeAppMapping: async (processName: string) => {
    try {
      const current = get().profile;
      const filtered = current.app_mappings.filter((m) => m.process_name !== processName);
      const updated = { ...current, app_mappings: filtered };
      set({ profile: updated });
      await safeInvoke('update_personalization_profile', { profile: updated });
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },
}));
