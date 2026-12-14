//! External Agent Store — Reactive Projection of Observed External Coding Agents

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type { AgentInstallation, AgentSession } from '../types/agents';

interface AgentStoreState {
  sessions: AgentSession[];
  installations: AgentInstallation[];
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchSessions: () => Promise<void>;
  fetchInstallations: () => Promise<void>;
}

let sessionsSeq = 0;
let installationsSeq = 0;

export const useAgentStore = create<AgentStoreState>((set) => ({
  sessions: [],
  installations: [],
  isLoading: false,
  error: null,

  fetchSessions: async () => {
    const seq = ++sessionsSeq;
    try {
      set({ isLoading: true });
      const sessions = await safeInvoke<AgentSession[]>('get_agent_sessions');
      if (seq !== sessionsSeq) return;
      set({ sessions, isLoading: false, error: null });
    } catch (err: unknown) {
      if (seq !== sessionsSeq) return;
      set({ error: String(err), isLoading: false });
    }
  },

  fetchInstallations: async () => {
    const seq = ++installationsSeq;
    try {
      const installations = await safeInvoke<AgentInstallation[]>('detect_agent_installations');
      if (seq !== installationsSeq) return;
      // A successful scan clears the previous failure banner.
      set({ installations, error: null });
    } catch (err: unknown) {
      if (seq !== installationsSeq) return;
      // Surface the failure: the old code only logged it, so a stale
      // "Installed" list was presented as current.
      set({ error: String(err) });
    }
  },
}));
