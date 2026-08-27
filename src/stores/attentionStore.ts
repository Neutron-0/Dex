//! Attention Store — Reactive Projection of Attention Subsystem & Diagnostics

import { create } from 'zustand';
import { safeInvoke, safeListen } from '../services/tauriBridge';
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

export const useAttentionStore = create<AttentionStoreState>((set) => ({
  mode: 'normal',
  latestDecision: null,
  diagnostics: null,
  isLoading: false,
  error: null,

  setMode: async (mode: AttentionMode) => {
    try {
      set({ mode });
      await safeInvoke('set_attention_mode', { mode });
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },

  fetchDiagnostics: async () => {
    try {
      set({ isLoading: true });
      const snap = await safeInvoke<DiagnosticSnapshot>('get_attention_diagnostics');
      set({ diagnostics: snap, mode: snap.current_mode, isLoading: false });
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  handleDecision: (decision: AttentionDecision) => {
    set({ latestDecision: decision });
  },
}));

// Initialize Global Tauri Event Listener for Attention Decisions
void safeListen<AttentionDecision>('attention:decision', (event) => {
  useAttentionStore.getState().handleDecision(event.payload);
});
