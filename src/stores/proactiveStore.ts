//! Proactive Assistance & Pet Presence Zustand Store

import { create } from 'zustand';
import { safeInvoke, listenOwned } from '../services/tauriBridge';
import type { PetPresenceState, ProactiveSuggestion } from '../types/proactive';

// Latest-wins sequencing for suggestion polls, plus tombstones for
// dismissed/accepted ids so a poll issued before the dismiss landed
// cannot resurrect the suggestion.
let suggestionsSeq = 0;
// Pet-state sequence shared by the push listener and fetch/mood/bubble
// writes: a fetch issued before a push event must not land over it.
let petStateSeq = 0;
const dismissedSuggestionIds = new Set<string>();

function tombstone(id: string) {
  dismissedSuggestionIds.add(id);
  // Bound tombstone growth (successful dismissals are retained for the
  // session by design): FIFO-evict beyond the cap.
  const MAX_TOMBSTONES = 500;
  while (dismissedSuggestionIds.size > MAX_TOMBSTONES) {
    const oldest = dismissedSuggestionIds.values().next().value;
    if (oldest === undefined) break;
    dismissedSuggestionIds.delete(oldest);
  }
}

interface ProactiveStoreState {
  suggestions: ProactiveSuggestion[];
  petState: PetPresenceState;
  isLoading: boolean;
  error: string | null;

  // Actions
  fetchSuggestions: () => Promise<void>;
  fetchPetState: () => Promise<void>;
  dismissSuggestion: (suggestionId: string) => Promise<void>;
  acceptSuggestion: (suggestionId: string) => Promise<string | null>;
  setPetMood: (mood: string) => Promise<void>;
  setPetSpeechBubble: (bubble?: string) => Promise<void>;
}

export const useProactiveStore = create<ProactiveStoreState>((set, get) => {
  // Listen for pet state IPC updates from backend
  void listenOwned<PetPresenceState>('proactive-store:pet-state', 'pet:state', (event) => {
    petStateSeq += 1;
    set({ petState: event.payload });
  });

  // Listen for real-time proactive suggestions IPC updates from backend
  void listenOwned<ProactiveSuggestion[]>('proactive-store:suggestions', 'proactive:suggestions', (event) => {
    if (event.payload) {
      set({
        suggestions: event.payload.filter((s) => !dismissedSuggestionIds.has(s.id)),
      });
    }
  });

  return {
    suggestions: [],
    petState: {
      mood: 'idle',
      speech_bubble: undefined,
      last_reaction_utc: new Date().toISOString(),
    },
    isLoading: false,
    error: null,

    fetchSuggestions: async () => {
      const seq = ++suggestionsSeq;
      try {
        const suggestions = await safeInvoke<ProactiveSuggestion[]>('get_proactive_suggestions');
        if (seq !== suggestionsSeq) return;
        set({
          suggestions: (suggestions || []).filter((s) => !dismissedSuggestionIds.has(s.id)),
          // A successful poll clears the previous failure banner.
          error: null,
        });
      } catch (err: unknown) {
        if (seq !== suggestionsSeq) return;
        set({ error: String(err) });
      }
    },

    fetchPetState: async () => {
      const seq = ++petStateSeq;
      try {
        const petState = await safeInvoke<PetPresenceState>('get_pet_state');
        if (seq !== petStateSeq) return;
        if (petState) {
          set({ petState, error: null });
        }
      } catch (err: unknown) {
        if (seq !== petStateSeq) return;
        set({ error: String(err) });
      }
    },

    dismissSuggestion: async (suggestionId: string) => {
      // Tombstone first: an in-flight poll that returns after this point
      // must not resurrect the dismissed suggestion.
      tombstone(suggestionId);
      try {
        await safeInvoke('dismiss_suggestion', { suggestionId });
        set((state) => ({
          suggestions: state.suggestions.filter((s) => s.id !== suggestionId),
          error: null,
        }));
      } catch (err: unknown) {
        dismissedSuggestionIds.delete(suggestionId);
        set({ error: String(err) });
      }
    },

    acceptSuggestion: async (suggestionId: string) => {
      // Look up the goal only. The suggestion stays in the feed until the
      // caller has actually started the run — dismissing first lost the
      // suggestion whenever the start was refused.
      try {
        const goal = await safeInvoke<string | null>('accept_suggestion', { suggestionId });
        if (!goal) {
          set({ error: 'This suggestion has no executable goal.' });
        }
        return goal;
      } catch (err: unknown) {
        set({ error: String(err) });
        return null;
      }
    },

    setPetMood: async (mood: string) => {
      const seq = ++petStateSeq;
      try {
        await safeInvoke('set_pet_mood', { mood });
        if (seq !== petStateSeq) return;
        set((state) => ({ petState: { ...state.petState, mood }, error: null }));
      } catch (err: unknown) {
        if (seq !== petStateSeq) return;
        set({ error: String(err) });
      }
    },

    setPetSpeechBubble: async (bubble?: string) => {
      const seq = ++petStateSeq;
      try {
        await safeInvoke('set_pet_speech_bubble', { bubble: bubble || null });
        if (seq !== petStateSeq) return;
        set((state) => ({
          petState: { ...state.petState, speech_bubble: bubble },
          error: null,
        }));
      } catch (err: unknown) {
        if (seq !== petStateSeq) return;
        set({ error: String(err) });
      }
    },
  };
});
