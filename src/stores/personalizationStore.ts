//! Personalization Store — Reactive Frontend Projection of PersonalizationManager

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { PersonalizationProfile } from '../types/personalization';

interface PersonalizationStoreState {
  profile: PersonalizationProfile;
  isLoading: boolean;
  error: string | null;
  /** True only after the backend profile loaded successfully. Updates are
   * refused before that: the hardcoded defaults would otherwise be written
   * back over the user's real stored mappings on the first edit. */
  profileLoaded: boolean;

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

// Last profile the backend confirmed (rollback target).
let confirmedProfile: PersonalizationProfile = { ...defaultProfile };
// Monotonic fetch sequence: stale fetches must not overwrite newer state.
let fetchSeq = 0;

export const usePersonalizationStore = create<PersonalizationStoreState>((set, get) => ({
  profile: defaultProfile,
  isLoading: false,
  error: null,
  profileLoaded: false,

  fetchProfile: async () => {
    const mySeq = ++fetchSeq;
    try {
      set({ isLoading: true });
      const profile = await safeInvoke<PersonalizationProfile>('get_personalization_profile');
      if (mySeq !== fetchSeq) return;
      confirmedProfile = profile;
      set({ profile, isLoading: false, error: null, profileLoaded: true });
    } catch (err: unknown) {
      if (mySeq !== fetchSeq) return;
      set({ error: String(err), isLoading: false });
    }
  },

  updateProfile: async (partial: Partial<PersonalizationProfile>) => {
    if (!get().profileLoaded) {
      const err = 'Personalization profile not loaded yet — cannot apply changes';
      set({ error: err });
      throw new Error(err);
    }
    const updated = { ...get().profile, ...partial };
    set({ profile: updated, error: null });
    try {
      await safeInvoke('update_personalization_profile', { profile: updated });
      // Only advance the confirmed snapshot if this update is still the
      // current one; a newer optimistic update owns the state now.
      if (get().profile === updated) {
        confirmedProfile = updated;
      }
    } catch (err: unknown) {
      // Roll back to the last confirmed profile only if this update is
      // still displayed; an older failure must not clobber a newer one.
      if (get().profile === updated) {
        set({ profile: confirmedProfile });
      }
      set({ error: String(err) });
      throw err;
    }
  },

  setAppMapping: async (processName: string, devCaseMode: string) => {
    if (!get().profileLoaded) {
      const err = 'Personalization profile not loaded yet — cannot apply changes';
      set({ error: err });
      throw new Error(err);
    }
    const current = get().profile;
    const filtered = current.app_mappings.filter((m) => m.process_name !== processName);
    filtered.push({ process_name: processName, dev_case_mode: devCaseMode });
    const updated = { ...current, app_mappings: filtered };
    set({ profile: updated, error: null });
    try {
      await safeInvoke('set_app_style_mapping', { processName, devCaseMode });
      if (get().profile === updated) {
        confirmedProfile = updated;
      }
    } catch (err: unknown) {
      if (get().profile === updated) {
        set({ profile: confirmedProfile });
      }
      set({ error: String(err) });
      throw err;
    }
  },

  removeAppMapping: async (processName: string) => {
    if (!get().profileLoaded) {
      const err = 'Personalization profile not loaded yet — cannot apply changes';
      set({ error: err });
      throw new Error(err);
    }
    const current = get().profile;
    const filtered = current.app_mappings.filter((m) => m.process_name !== processName);
    const updated = { ...current, app_mappings: filtered };
    set({ profile: updated, error: null });
    try {
      await safeInvoke('update_personalization_profile', { profile: updated });
      if (get().profile === updated) {
        confirmedProfile = updated;
      }
    } catch (err: unknown) {
      if (get().profile === updated) {
        set({ profile: confirmedProfile });
      }
      set({ error: String(err) });
      throw err;
    }
  },
}));
