//! Proactive Assistance & Pet Presence Zustand Store

import { create } from 'zustand';
import { safeInvoke, safeListen } from '../services/tauriBridge';
import type { PetPresenceState, ProactiveSuggestion } from '../types/proactive';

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
  void safeListen<PetPresenceState>('pet:state', (event) => {
    set({ petState: event.payload });
  });

  // Listen for real-time proactive suggestions IPC updates from backend
  void safeListen<ProactiveSuggestion[]>('proactive:suggestions', (event) => {
    if (event.payload) {
      set({ suggestions: event.payload });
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
      try {
        const suggestions = await safeInvoke<ProactiveSuggestion[]>('get_proactive_suggestions');
        set({ suggestions: suggestions || [] });
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    fetchPetState: async () => {
      try {
        const petState = await safeInvoke<PetPresenceState>('get_pet_state');
        if (petState) {
          set({ petState });
        }
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    dismissSuggestion: async (suggestionId: string) => {
      try {
        await safeInvoke('dismiss_suggestion', { suggestionId });
        set((state) => ({
          suggestions: state.suggestions.filter((s) => s.id !== suggestionId),
        }));
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    acceptSuggestion: async (suggestionId: string) => {
      try {
        const goal = await safeInvoke<string | null>('accept_suggestion', { suggestionId });
        set((state) => ({
          suggestions: state.suggestions.filter((s) => s.id !== suggestionId),
        }));
        return goal;
      } catch (err: unknown) {
        set({ error: String(err) });
        return null;
      }
    },

    setPetMood: async (mood: string) => {
      try {
        await safeInvoke('set_pet_mood', { mood });
        set((state) => ({ petState: { ...state.petState, mood } }));
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },

    setPetSpeechBubble: async (bubble?: string) => {
      try {
        await safeInvoke('set_pet_speech_bubble', { bubble: bubble || null });
        set((state) => ({ petState: { ...state.petState, speech_bubble: bubble } }));
      } catch (err: unknown) {
        set({ error: String(err) });
      }
    },
  };
});
