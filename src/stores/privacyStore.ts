//! Privacy Store — Reactive Projections of PrivacyGate, Egress & Feature Flags

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { FeatureFlags, PrivacyPolicy, ResolvedCapabilities } from '../types/privacy';

interface PrivacyStoreState {
  policy: PrivacyPolicy;
  flags: FeatureFlags;
  capabilities: ResolvedCapabilities | null;
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchPolicy: () => Promise<void>;
  updatePolicy: (policy: Partial<PrivacyPolicy>) => Promise<void>;
  fetchCapabilities: () => Promise<void>;
  updateFlags: (flags: Partial<FeatureFlags>) => Promise<void>;
}

const defaultPolicy: PrivacyPolicy = {
  allow_audio_capture: true,
  allow_screen_capture: false,
  allow_window_inspection: true,
  allow_clipboard_read: false,
  allow_selected_text: true,
  allow_workspace_inspection: true,
  allow_agent_observation: true,
  allow_cloud_egress: false,
  allow_telemetry: false,
  local_only_mode: true,
  // Opt-in consent for the local bridge to inject input. Keep it in the
  // default policy: an omitted field deserializes to `false`, so a policy
  // saved before the backend answered would silently revoke the consent.
  allow_bridge_actuation: false,
  max_egress_sensitivity: 'internal',
  retention_days: 7,
};

const defaultFlags: FeatureFlags = {
  voice_enabled: true,
  hands_free_enabled: false,
  agent_monitoring_enabled: true,
  attention_enabled: true,
  timeline_enabled: true,
  cloud_fallback_enabled: false,
};

export const usePrivacyStore = create<PrivacyStoreState>((set, get) => ({
  policy: defaultPolicy,
  flags: defaultFlags,
  capabilities: null,
  isLoading: false,
  error: null,

  fetchPolicy: async () => {
    try {
      set({ isLoading: true });
      const policy = await safeInvoke<PrivacyPolicy>('get_privacy_policy');
      set({ policy, isLoading: false, error: null });
      void get().fetchCapabilities();
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  updatePolicy: async (partialPolicy: Partial<PrivacyPolicy>) => {
    const previous = get().policy;
    const updated = { ...previous, ...partialPolicy };
    set({ policy: updated });
    try {
      await safeInvoke('update_privacy_policy', { policy: updated });
      void get().fetchCapabilities();
    } catch (err: unknown) {
      // Roll back the optimistic update: the backend still holds the old
      // policy, and showing the new one would misrepresent permissions
      // (e.g. local-only appearing on while egress stays allowed).
      set({ policy: previous, error: String(err) });
    }
  },

  fetchCapabilities: async () => {
    try {
      const capabilities = await safeInvoke<ResolvedCapabilities>('resolve_feature_flags', {
        flags: get().flags,
      });
      set({ capabilities });
    } catch (err: unknown) {
      console.warn('Failed to resolve capabilities:', err);
    }
  },

  updateFlags: async (partialFlags: Partial<FeatureFlags>) => {
    const updated = { ...get().flags, ...partialFlags };
    set({ flags: updated });
    await get().fetchCapabilities();
  },
}));
