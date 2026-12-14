//! Voice Store — Reactive Projection of Voice Subsystem State

import { create } from 'zustand';
import { safeInvoke, listenOwned } from '../services/tauriBridge';
import type {
  DictationMode,
  LanguageProfile,
  SomBadgeItem,
  VoiceEvent,
  VoiceLatencyMetrics,
  VoiceSessionType,
  VoiceState,
} from '../types/voice';

interface VoiceStoreState {
  state: VoiceState;
  mode: DictationMode | null;
  sessionType: VoiceSessionType;
  sessionId: string | null;
  audioLevel: number;
  db: number;
  lastTranscript: string | null;
  assistantFeedback: string | null;
  /** Visual-only progress narration (e.g. "Processing: …"). Never spoken. */
  actionStatus: string | null;
  lastMetrics: VoiceLatencyMetrics | null;
  error: string | null;
  dictionary: string[];
  profile: LanguageProfile;
  /** True once the backend profile was read successfully. */
  profileLoaded: boolean;
  somBadges: SomBadgeItem[];

  // Actions
  startDictation: (mode?: DictationMode) => Promise<void>;
  startAssistant: (mode?: DictationMode) => Promise<void>;
  stopDictation: () => Promise<void>;
  cancelDictation: () => Promise<void>;
  setSomBadges: (badges: SomBadgeItem[]) => void;
  clearSomBadges: () => void;
  handleVoiceEvent: (event: VoiceEvent) => void;
  fetchDictionary: () => Promise<void>;
  addDictionaryTerm: (term: string) => Promise<void>;
  removeDictionaryTerm: (term: string) => Promise<void>;
  fetchProfile: () => Promise<void>;
  updateProfile: (profile: Partial<LanguageProfile>) => Promise<void>;
  reset: () => void;
}

const defaultProfile: LanguageProfile = {
  spoken_punctuation: true,
  remove_fillers: true,
  auto_capitalize: true,
  dev_case_mode: 'normal',
  language: 'en',
};

// Synchronous single-flight for session starts: rapid double-presses (F8
// keydown + global hotkey, double-clicks) both read state!=='listening'
// before either await lands and used to double-start backend sessions.
let startInFlight = false;

// Last language profile the backend confirmed (rollback target).
let confirmedProfile: LanguageProfile = { ...defaultProfile };
// Monotonic fetch sequence for fetchProfile.
let fetchProfileSeq = 0;

export const useVoiceStore = create<VoiceStoreState>((set, get) => ({
  state: 'idle',
  mode: null,
  sessionType: 'dictation',
  sessionId: null,
  audioLevel: 0,
  db: -100,
  lastTranscript: null,
  assistantFeedback: null,
  actionStatus: null,
  lastMetrics: null,
  error: null,
  dictionary: [],
  profile: defaultProfile,
  profileLoaded: false,
  somBadges: [],

  setSomBadges: (badges) => set({ somBadges: badges }),
  clearSomBadges: () => set({ somBadges: [] }),

  startDictation: async (mode = 'push_to_talk') => {
    if (startInFlight) return;
    startInFlight = true;
    try {
      set({ error: null, mode, sessionType: 'dictation', assistantFeedback: null, actionStatus: null });
      const sessionId = await safeInvoke<string>('start_dictation', { mode });
      set({ state: 'listening', sessionId });
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    } finally {
      startInFlight = false;
    }
  },

  startAssistant: async (mode = 'toggle') => {
    if (startInFlight) return;
    startInFlight = true;
    try {
      set({ error: null, mode, sessionType: 'assistant', assistantFeedback: null, actionStatus: null });
      const sessionId = await safeInvoke<string>('start_assistant', { mode });
      set({ state: 'listening', sessionId });
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    } finally {
      startInFlight = false;
    }
  },

  stopDictation: async () => {
    try {
      set({ state: 'transcribing' });
      await safeInvoke<string | null>('stop_dictation');
      // Reconcile with the backend: if the completion events were missed,
      // don't stay stuck in 'transcribing' forever.
      const backendState = await safeInvoke<string>('get_voice_state').catch(() => null);
      if (backendState === 'idle' && get().state === 'transcribing') {
        set({ state: 'idle' });
      }
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    }
  },

  cancelDictation: async () => {
    try {
      set({ state: 'cancellation_requested' });
      await safeInvoke('cancel_dictation');
      set({ state: 'cancelled', mode: null, audioLevel: 0 });
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    }
  },

  fetchDictionary: async () => {
    try {
      const terms = await safeInvoke<string[]>('get_dictionary');
      set({ dictionary: terms || [] });
    } catch (err) {
      console.warn('Failed to fetch dictionary:', err);
    }
  },

  addDictionaryTerm: async (term: string) => {
    try {
      await safeInvoke('add_dictionary_term', { term });
      await get().fetchDictionary();
    } catch (err: unknown) {
      set({ error: String(err) });
      throw err;
    }
  },

  removeDictionaryTerm: async (term: string) => {
    try {
      await safeInvoke('remove_dictionary_term', { term });
      await get().fetchDictionary();
    } catch (err: unknown) {
      set({ error: String(err) });
      throw err;
    }
  },

  fetchProfile: async () => {
    const mySeq = ++fetchProfileSeq;
    try {
      const profile = await safeInvoke<LanguageProfile>('get_language_profile');
      if (mySeq !== fetchProfileSeq) return;
      if (profile) {
        confirmedProfile = profile;
        set({ profile, profileLoaded: true, error: null });
      }
    } catch (err: unknown) {
      if (mySeq !== fetchProfileSeq) return;
      // The backend profile is unknown: the local defaults must not be
      // written back, or unrelated preferences (language, casing) reset.
      set({ error: String(err), profileLoaded: false });
    }
  },

  updateProfile: async (partial: Partial<LanguageProfile>) => {
    if (!get().profileLoaded) {
      const message =
        'Language profile could not be loaded — refusing to overwrite your preferences with defaults.';
      set({ error: message });
      throw new Error(message);
    }
    const updated = { ...get().profile, ...partial };
    set({ profile: updated, error: null });
    try {
      await safeInvoke('update_language_profile', { profile: updated });
      if (get().profile === updated) {
        confirmedProfile = updated;
      }
    } catch (err: unknown) {
      // Roll back to the last confirmed profile only if this update is
      // still displayed; an older failure must not erase a newer success.
      if (get().profile === updated) {
        set({ profile: confirmedProfile });
      }
      set({ error: String(err) });
      throw err;
    }
  },

  handleVoiceEvent: (event: VoiceEvent) => {
    // Drop stale-session events: a previous session's late AudioLevel/
    // Partial/Transcription events must not overwrite the new session.
    const currentSessionId = get().sessionId;
    const eventSessionId = (event.payload as { session_id?: string } | undefined)?.session_id;
    if (
      event.type !== 'RecordingStarted' &&
      currentSessionId &&
      eventSessionId &&
      eventSessionId !== currentSessionId
    ) {
      return;
    }
    switch (event.type) {
      case 'RecordingStarted':
        set({ state: 'listening', sessionId: event.payload.session_id, mode: event.payload.mode, sessionType: event.payload.session_type });
        break;

      case 'AudioLevel':
        set({ audioLevel: event.payload.level, db: event.payload.db });
        break;

      case 'PartialTranscript':
        set({ lastTranscript: event.payload.partial });
        break;

      case 'TranscriptionReady':
        set({ lastTranscript: event.payload.transcript, state: 'transcribing' });
        break;

      case 'DictationInserted':
        set({
          lastTranscript: event.payload.inserted_text,
          lastMetrics: event.payload.metrics,
          state: 'idle',
        });
        break;

      case 'AssistantActionStarted':
        // Progress narration is visual only: it must never reach TTS.
        // Only AssistantActionCompleted's result_summary is spoken.
        set({
          actionStatus: `Processing: ${event.payload.action_text}`,
          state: 'routing',
        });
        break;

      case 'AssistantActionCompleted':
        set({
          assistantFeedback: event.payload.result_summary,
          actionStatus: null,
          state: 'idle',
        });
        break;

      case 'Cancelled':
        set({ state: 'cancelled', audioLevel: 0, actionStatus: null });
        break;

      case 'Error':
        set({ state: 'error', error: event.payload.error, actionStatus: null });
        break;

      default:
        break;
    }
  },

  reset: () =>
    set({
      state: 'idle',
      mode: null,
      sessionType: 'dictation',
      sessionId: null,
      audioLevel: 0,
      db: -100,
      assistantFeedback: null,
      actionStatus: null,
      error: null,
    }),
}));

// Initialize Global Tauri Event Listener for Voice
void listenOwned<VoiceEvent>('voice-store:event', 'voice:event', (event) => {
  useVoiceStore.getState().handleVoiceEvent(event.payload);
});
