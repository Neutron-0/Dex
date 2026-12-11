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

// Monotonic fetch sequence: polling responses that land out of order must
// not overwrite fresher snapshots (latest request wins).
let diagnosticsSeq = 0;

export const useAttentionStore = create<AttentionStoreState>((set, get) => ({
  mode: 'normal',
  latestDecision: null,
  diagnostics: null,
  isLoading: false,
  error: null,

  setMode: async (mode: AttentionMode) => {
    const previous = get().mode;
    set({ mode });
    try {
      await safeInvoke('set_attention_mode', { mode });
    } catch (err: unknown) {
      set({ mode: previous, error: String(err) });
    }
  },

  fetchDiagnostics: async () => {
    const seq = ++diagnosticsSeq;
    try {
      set({ isLoading: true });
      const snap = await safeInvoke<DiagnosticSnapshot>('get_attention_diagnostics');
      if (seq !== diagnosticsSeq) return;
      set({ diagnostics: snap, mode: snap.current_mode, isLoading: false });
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
