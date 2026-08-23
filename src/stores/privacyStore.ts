//! Privacy Store — Reactive Projections of PrivacyGate & Signal Permissions

import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import type { PrivacyPolicy } from '../types/privacy';

interface PrivacyStoreState {
  policy: PrivacyPolicy;
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchPolicy: () => Promise<void>;
  updatePolicy: (policy: Partial<PrivacyPolicy>) => Promise<void>;
}

const defaultPolicy: PrivacyPolicy = {
  allow_audio_capture: true,
  allow_screen_capture: false,
  allow_window_inspection: true,
  allow_agent_observation: true,
  allow_cloud_egress: false,
  allow_telemetry: false,
  local_only_mode: true,
  retention_days: 7,
};

export const usePrivacyStore = create<PrivacyStoreState>((set, get) => ({
  policy: defaultPolicy,
  isLoading: false,
  error: null,

  fetchPolicy: async () => {
    try {
      set({ isLoading: true });
      const policy = await invoke<PrivacyPolicy>('get_privacy_policy');
      set({ policy, isLoading: false, error: null });
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  updatePolicy: async (partialPolicy: Partial<PrivacyPolicy>) => {
    try {
      const updated = { ...get().policy, ...partialPolicy };
      set({ policy: updated });
      await invoke('update_privacy_policy', { policy: updated });
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },
}));
