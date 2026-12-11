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

let snapshotSeq = 0;

export const useContextStore = create<ContextStoreState>((set) => ({
  snapshot: null,
  isLoading: false,
  error: null,

  fetchSnapshot: async (purpose = 'diagnostics') => {
    const seq = ++snapshotSeq;
    try {
      set({ isLoading: true });
      const snapshot = await safeInvoke<ContextSnapshot>('get_context_snapshot', { purpose });
      if (seq !== snapshotSeq) return;
      set({ snapshot, isLoading: false, error: null });
    } catch (err: unknown) {
      if (seq !== snapshotSeq) return;
      set({ error: String(err), isLoading: false });
    }
  },

  invalidate: async () => {
    const seq = ++snapshotSeq;
    try {
      await safeInvoke('invalidate_context');
      const snapshot = await safeInvoke<ContextSnapshot>('get_context_snapshot', { purpose: 'diagnostics' });
      if (seq !== snapshotSeq) return;
      set({ snapshot });
    } catch (err: unknown) {
      console.warn('Failed to invalidate context:', err);
    }
  },
}));
