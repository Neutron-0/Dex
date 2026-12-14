//! Onboarding Store — Reactive First-Run & Environment Diagnostics Coordinator

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { EnvironmentReport, OnboardingStatus } from '../types/onboarding';

interface OnboardingStoreState {
  status: OnboardingStatus;
  report: EnvironmentReport | null;
  currentStep: number;
  selectedProvider: string;
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchStatus: () => Promise<void>;
  fetchReport: () => Promise<void>;
  setStep: (step: number) => void;
  setSelectedProvider: (provider: string) => void;
  completeOnboarding: () => Promise<void>;
  resetOnboarding: () => Promise<void>;
}

// Monotonic fetch sequence for status checks (retry vs initial race).
let fetchStatusSeq = 0;

export const useOnboardingStore = create<OnboardingStoreState>((set, get) => ({
  status: {
    // Optimistic default avoids flashing the wizard for returning users
    // before the check resolves; a FAILED check leaves this in place but
    // records `error`, which the layout surfaces with a retry (otherwise
    // a first-run user with broken IPC would never see onboarding).
    is_completed: true,
    current_step: 1,
    default_provider: 'local-offline',
  },
  report: null,
  currentStep: 1,
  selectedProvider: 'local-offline',
  isLoading: false,
  error: null,

  fetchStatus: async () => {
    const mySeq = ++fetchStatusSeq;
    try {
      set({ isLoading: true });
      const status = await safeInvoke<OnboardingStatus>('get_onboarding_status');
      if (mySeq !== fetchStatusSeq) return;
      set({ status, currentStep: status.current_step, isLoading: false, error: null });
    } catch (err: unknown) {
      if (mySeq !== fetchStatusSeq) return;
      set({ error: String(err), isLoading: false });
    }
  },

  fetchReport: async () => {
    try {
      const report = await safeInvoke<EnvironmentReport>('get_environment_report');
      set({ report });
    } catch (err: unknown) {
      console.warn('Failed to fetch environment report:', err);
    }
  },

  setStep: (step: number) => {
    set({ currentStep: step });
  },

  setSelectedProvider: (provider: string) => {
    set({ selectedProvider: provider });
  },

  completeOnboarding: async () => {
    try {
      const provider = get().selectedProvider;
      await safeInvoke('complete_onboarding', { defaultProvider: provider });
      set((s) => ({ status: { ...s.status, is_completed: true } }));
    } catch (err: unknown) {
      set({ error: String(err) });
      // Rethrow so callers (wizard) can surface the failure instead of
      // silently appearing to complete setup.
      throw err;
    }
  },

  resetOnboarding: async () => {
    try {
      await safeInvoke('reset_onboarding');
      set({
        status: { is_completed: false, current_step: 1, default_provider: 'local-offline' },
        currentStep: 1,
      });
    } catch (err: unknown) {
      set({ error: String(err) });
      throw err;
    }
  },
}));
