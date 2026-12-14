//! Attention Store — Reactive Projection of Attention Subsystem & Diagnostics

import { create } from 'zustand';
import { safeInvoke, listenOwned } from '../services/tauriBridge';
import type { AttentionDecision, AttentionMode, DiagnosticSnapshot } from '../types/attention';

interface AttentionStoreState {
  mode: AttentionMode;
  latestDecision: AttentionDecision | null;
  diagnostics: DiagnosticSnapshot | null;
  isLoading: boolean;
  error: string | null;

  // Actions
  setMode: (mode: AttentionMode) => Promise<void>;
  fetchDiagnostics: () => Promise<void>;
  handleDecision: (decision: AttentionDecision) => void;
}

// Monotonic sequence shared by polls and mode writes: a poll that started
// before a mode change must not land its older snapshot (mode +
// confirmedMode) over the fresh write when it resolves late.
let diagnosticsSeq = 0;

// Last mode the backend confirmed. A failed write rolls back to this value
// (not to the snapshot taken before the request), so a concurrent
// successful mode change is never reverted by an older failure.
let confirmedMode: AttentionMode = 'normal';

export const useAttentionStore = create<AttentionStoreState>((set, get) => ({
  mode: 'normal',
  latestDecision: null,
  diagnostics: null,
  isLoading: false,
  error: null,

  setMode: async (mode: AttentionMode) => {
    const mySeq = ++diagnosticsSeq;
    set({ mode, error: null });
    try {
      await safeInvoke('set_attention_mode', { mode });
      // Only advance the confirmed snapshot if no newer write/poll has
      // superseded this one, and don't clobber a newer optimistic mode.
      if (mySeq === diagnosticsSeq && get().mode === mode) {
        confirmedMode = mode;
      }
    } catch (err: unknown) {
      if (get().mode === mode) {
        set({ mode: confirmedMode });
      }
      set({ error: String(err) });
      throw err;
    }
  },

  fetchDiagnostics: async () => {
    const seq = ++diagnosticsSeq;
    try {
      set({ isLoading: true });
      const snap = await safeInvoke<DiagnosticSnapshot>('get_attention_diagnostics');
      if (seq !== diagnosticsSeq) return;
      confirmedMode = snap.current_mode;
      set({ diagnostics: snap, mode: snap.current_mode, isLoading: false, error: null });
    } catch (err: unknown) {
      if (seq !== diagnosticsSeq) return;
      set({ error: String(err), isLoading: false });
    }
  },

  handleDecision: (decision: AttentionDecision) => {
    set({ latestDecision: decision });
  },
}));

// Initialize Global Tauri Event Listener for Attention Decisions
void listenOwned<AttentionDecision>('attention-store:decision', 'attention:decision', (event) => {
  useAttentionStore.getState().handleDecision(event.payload);
});
