//! Privacy Store — Reactive Projections of PrivacyGate, Egress & Feature Flags

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { FeatureFlags, PrivacyPolicy, ResolvedCapabilities } from '../types/privacy';

interface PrivacyStoreState {
  policy: PrivacyPolicy;
  /** True once the backend policy has been read successfully. Until then
   *  the local defaults are NOT authoritative and must not be written
   *  back — that would reset unrelated permissions to their defaults. */
  policyLoaded: boolean;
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

// Last policy the backend confirmed. Rollbacks restore this value, not a
// snapshot taken before the failed update: with overlapping updates the
// stale snapshot would erase a newer, successfully applied change.
let confirmedPolicy: PrivacyPolicy = { ...defaultPolicy };
// Monotonic fetch sequence: a slow earlier fetch must not overwrite the
// confirmed snapshot (or the loaded flag) of a newer one.
let fetchPolicySeq = 0;

export const usePrivacyStore = create<PrivacyStoreState>((set, get) => ({
  policy: defaultPolicy,
  policyLoaded: false,
  flags: defaultFlags,
  capabilities: null,
  isLoading: false,
  error: null,

  fetchPolicy: async () => {
    const mySeq = ++fetchPolicySeq;
    try {
      set({ isLoading: true });
      const policy = await safeInvoke<PrivacyPolicy>('get_privacy_policy');
      if (mySeq !== fetchPolicySeq) return;
      confirmedPolicy = policy;
      set({ policy, policyLoaded: true, isLoading: false, error: null });
      void get().fetchCapabilities();
    } catch (err: unknown) {
      if (mySeq !== fetchPolicySeq) return;
      set({ error: String(err), isLoading: false, policyLoaded: false });
    }
  },

  updatePolicy: async (partialPolicy: Partial<PrivacyPolicy>) => {
    if (!get().policyLoaded) {
      // The backend policy was never read: the local defaults are guesses,
      // and writing them would silently reset permissions the user set.
      const message =
        'Privacy policy could not be loaded — refusing to overwrite your permissions with defaults. Reload and try again.';
      set({ error: message });
      throw new Error(message);
    }
    const updated = { ...get().policy, ...partialPolicy };
    set({ policy: updated });
    try {
      await safeInvoke('update_privacy_policy', { policy: updated });
      if (get().policy === updated) {
        confirmedPolicy = updated;
      }
      set({ error: null });
      void get().fetchCapabilities();
    } catch (err: unknown) {
      // Roll back to the last *confirmed* policy only if this update is
      // still displayed; an older failure must not erase a newer change.
      if (get().policy === updated) {
        set({ policy: confirmedPolicy });
      }
      set({ error: String(err) });
      throw err;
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
