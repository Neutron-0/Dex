//! Activity Timeline Store — Isolated Reactive Projection

import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { ActivityItem } from '../types/activity';

interface TimelineStoreState {
  activities: ActivityItem[];
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchSnapshot: (limit?: number) => Promise<void>;
  addActivity: (activity: ActivityItem) => void;
  clearTimeline: () => Promise<void>;
}

export const useTimelineStore = create<TimelineStoreState>((set) => ({
  activities: [],
  isLoading: false,
  error: null,

  fetchSnapshot: async (limit = 100) => {
    try {
      set({ isLoading: true, error: null });
      const items = await invoke<ActivityItem[]>('get_timeline_snapshot', { limit });
      set({ activities: items, isLoading: false });
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  addActivity: (activity: ActivityItem) => {
    set((state) => {
      // Check if item already exists by ID
      const existingIndex = state.activities.findIndex((a) => a.id === activity.id);
      if (existingIndex >= 0) {
        const updated = [...state.activities];
        updated[existingIndex] = activity;
        return { activities: updated };
      }
      // New item (newest first, bound to 200 items in memory)
      return {
        activities: [activity, ...state.activities].slice(0, 200),
      };
    });
  },

  clearTimeline: async () => {
    try {
      await invoke('clear_timeline');
      set({ activities: [] });
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },
}));

// Initialize Global Tauri Event Listener for Activities
if (typeof window !== 'undefined') {
  listen<ActivityItem>('activity:event', (event) => {
    useTimelineStore.getState().addActivity(event.payload);
  }).catch((err) => {
    console.warn('Failed to attach activity:event listener:', err);
  });
}
