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

export const useAgentStore = create<AgentStoreState>((set) => ({
  sessions: [],
  installations: [],
  isLoading: false,
  error: null,

  fetchSessions: async () => {
    try {
      set({ isLoading: true });
      const sessions = await safeInvoke<AgentSession[]>('get_agent_sessions');
      set({ sessions, isLoading: false, error: null });
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  fetchInstallations: async () => {
    try {
      const installations = await safeInvoke<AgentInstallation[]>('detect_agent_installations');
      set({ installations });
    } catch (err: unknown) {
      console.warn('Failed to detect agent installations:', err);
    }
  },
}));
