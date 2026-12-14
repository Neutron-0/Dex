//! Activity Timeline Store — Isolated Reactive Projection

import { create } from 'zustand';
import { safeInvoke, listenOwned } from '../services/tauriBridge';
import type { ActivityItem } from '../types/activity';

interface TimelineStoreState {
  activities: ActivityItem[];
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchSnapshot: (limit?: number) => Promise<void>;
  addActivity: (activity: ActivityItem) => void;
  clearTimeline: () => Promise<void>;
  /** Drop the local projection without a backend call (used after a
   * backend data wipe, where the snapshot is already gone). */
  clearLocal: () => void;
}

let snapshotSeq = 0;

export const useTimelineStore = create<TimelineStoreState>((set, get) => ({
  activities: [],
  isLoading: false,
  error: null,

  fetchSnapshot: async (limit = 100) => {
    const seq = ++snapshotSeq;
    const startedAtMs = Date.now();
    try {
      set({ isLoading: true, error: null });
      const items = await safeInvoke<ActivityItem[]>('get_timeline_snapshot', { limit });
      if (seq !== snapshotSeq) return;
      // Merge instead of replace: live `activity:event` items that arrived
      // while the snapshot was in flight are not part of it, and replacing
      // the array made them vanish until the next refresh. Only items at
      // or after this fetch started count as "live" — older local items
      // absent from the snapshot were cleared/deleted backend-side and
      // must not resurrect.
      const snapshotIds = new Set((items || []).map((i) => i.id));
      const liveOnly = get().activities.filter(
        (a) => !snapshotIds.has(a.id) && (a.timestamp_ms ?? 0) >= startedAtMs
      );
      const merged = [...liveOnly, ...(items || [])]
        .sort((a, b) => (b.timestamp_ms ?? 0) - (a.timestamp_ms ?? 0))
        .slice(0, 200);
      set({ activities: merged, isLoading: false });
    } catch (err: unknown) {
      if (seq !== snapshotSeq) return;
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
        updated.sort((a, b) => (b.timestamp_ms ?? 0) - (a.timestamp_ms ?? 0));
        return { activities: updated };
      }
      // New item (newest first, bound to 200 items in memory). Re-sort by
      // timestamp so an in-place update with a newer timestamp doesn't
      // keep its stale position.
      return {
        activities: [activity, ...state.activities]
          .sort((a, b) => (b.timestamp_ms ?? 0) - (a.timestamp_ms ?? 0))
          .slice(0, 200),
      };
    });
  },

  clearTimeline: async () => {
    // Invalidate any in-flight snapshot fetch first, so its merge cannot
    // resurrect the just-cleared items. The stale fetch returns without
    // clearing isLoading, so the clearers must clear it themselves or
    // the refresh button stays disabled forever.
    ++snapshotSeq;
    try {
      await safeInvoke('clear_timeline');
      set({ activities: [], isLoading: false });
    } catch (err: unknown) {
      set({ error: String(err), isLoading: false });
    }
  },

  clearLocal: () => {
    ++snapshotSeq;
    set({ activities: [], error: null, isLoading: false });
  },
}));

// Initialize Global Tauri Event Listener for Activities
void listenOwned<ActivityItem>('timeline-store:activity', 'activity:event', (event) => {
  useTimelineStore.getState().addActivity(event.payload);
});
