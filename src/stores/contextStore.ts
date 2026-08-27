//! Context Store — Reactive Frontend Projection of ContextEngine

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { ContextSnapshot } from '../types/context';

interface ContextStoreState {
  snapshot: ContextSnapshot | null;
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchSnapshot: (purpose?: string) => Promise<void>;
  invalidate: () => Promise<void>;
}

export const useContextStore = create<ContextStoreState>((set) => ({
  snapshot: null,
  isLoading: false,
  error: null,

  fetchSnapshot: async (purpose = 'diagnostics') => {
    try {
      set({ isLoading: true });
      const snapshot = await safeInvoke<ContextSnapshot>('get_context_snapshot', { purpose });
      set({ snapshot, isLoading: false, error: null });
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  invalidate: async () => {
    try {
      await safeInvoke('invalidate_context');
      const snapshot = await safeInvoke<ContextSnapshot>('get_context_snapshot', { purpose: 'diagnostics' });
      set({ snapshot });
    } catch (err: unknown) {
      console.warn('Failed to invalidate context:', err);
    }
  },
}));
