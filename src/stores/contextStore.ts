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
    set({ isLoading: true, error: null });
    try {
      const snapshot = await safeInvoke<ContextSnapshot>('get_context_snapshot', { purpose });
      if (seq !== snapshotSeq) return;
      set({ snapshot, isLoading: false });
    } catch (err: unknown) {
      if (seq !== snapshotSeq) return;
      set({ error: String(err), isLoading: false });
    }
  },

  invalidate: async () => {
    // Same sequence space as fetchSnapshot: a stale fetch must not land
    // after the invalidation, and the loading flag must always be cleared
    // (it used to stay true forever, disabling the refresh button).
    const seq = ++snapshotSeq;
    set({ isLoading: true, error: null });
    try {
      await safeInvoke('invalidate_context');
      // A newer fetch superseded us during the invalidate await: don't
      // spend a second capture (and don't land stale state).
      if (seq !== snapshotSeq) return;
      const snapshot = await safeInvoke<ContextSnapshot>('get_context_snapshot', { purpose: 'diagnostics' });
      if (seq !== snapshotSeq) return;
      set({ snapshot, isLoading: false });
    } catch (err: unknown) {
      if (seq !== snapshotSeq) return;
      set({ error: String(err), isLoading: false });
    }
  },
}));
