//! Voice Store — Reactive Projection of Voice Subsystem State

import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  DictationMode,
  LanguageProfile,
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
  lastMetrics: VoiceLatencyMetrics | null;
  error: string | null;
  dictionary: string[];
  profile: LanguageProfile;

  // Actions
  startDictation: (mode?: DictationMode) => Promise<void>;
  startAssistant: (mode?: DictationMode) => Promise<void>;
  stopDictation: () => Promise<void>;
  cancelDictation: () => Promise<void>;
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

export const useVoiceStore = create<VoiceStoreState>((set, get) => ({
  state: 'idle',
  mode: null,
  sessionType: 'dictation',
  sessionId: null,
  audioLevel: 0,
  db: -100,
  lastTranscript: null,
  assistantFeedback: null,
  lastMetrics: null,
  error: null,
  dictionary: [],
  profile: defaultProfile,

  startDictation: async (mode = 'push_to_talk') => {
    try {
      set({ error: null, mode, sessionType: 'dictation', assistantFeedback: null });
      const sessionId = await invoke<string>('start_dictation', { mode });
      set({ state: 'listening', sessionId });
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    }
  },

  startAssistant: async (mode = 'toggle') => {
    try {
      set({ error: null, mode, sessionType: 'assistant', assistantFeedback: null });
      const sessionId = await invoke<string>('start_assistant', { mode });
      set({ state: 'listening', sessionId });
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    }
  },

  stopDictation: async () => {
    try {
      set({ state: 'transcribing' });
      await invoke<string | null>('stop_dictation');
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    }
  },

  cancelDictation: async () => {
    try {
      set({ state: 'cancellation_requested' });
      await invoke('cancel_dictation');
      set({ state: 'cancelled', mode: null, audioLevel: 0 });
    } catch (err: unknown) {
      set({ state: 'error', error: String(err) });
    }
  },

  fetchDictionary: async () => {
    try {
      const terms = await invoke<string[]>('get_dictionary');
      set({ dictionary: terms });
    } catch (err) {
      console.warn('Failed to fetch dictionary:', err);
    }
  },

  addDictionaryTerm: async (term: string) => {
    try {
      await invoke('add_dictionary_term', { term });
      await get().fetchDictionary();
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },

  removeDictionaryTerm: async (term: string) => {
    try {
      await invoke('remove_dictionary_term', { term });
      await get().fetchDictionary();
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },

  fetchProfile: async () => {
    try {
      const profile = await invoke<LanguageProfile>('get_language_profile');
      set({ profile });
    } catch (err) {
      console.warn('Failed to fetch language profile:', err);
    }
  },

  updateProfile: async (partial: Partial<LanguageProfile>) => {
    try {
      const current = get().profile;
      const updated = { ...current, ...partial };
      set({ profile: updated });
      await invoke('update_language_profile', { profile: updated });
    } catch (err: unknown) {
      set({ error: String(err) });
    }
  },

  handleVoiceEvent: (event: VoiceEvent) => {
    switch (event.type) {
      case 'RecordingStarted':
        set({
          state: 'listening',
          sessionId: event.payload.session_id,
          mode: event.payload.mode,
          sessionType: event.payload.session_type,
          error: null,
        });
        break;

      case 'AudioLevel':
        if (get().sessionId === event.payload.session_id) {
          set({
            audioLevel: event.payload.level,
            db: event.payload.db,
          });
        }
        break;

      case 'PartialTranscript':
        set({ lastTranscript: event.payload.partial });
        break;

      case 'TranscriptionReady':
        set({
          state: 'routing',
          lastTranscript: event.payload.transcript,
        });
        break;

      case 'DictationInserted':
        set({
          state: 'idle',
          lastTranscript: event.payload.inserted_text,
          lastMetrics: event.payload.metrics,
          audioLevel: 0,
          mode: null,
        });
        break;

      case 'AssistantActionStarted':
        set({
          state: 'routing',
          assistantFeedback: event.payload.action_text,
        });
        break;

      case 'AssistantActionCompleted':
        set({
          assistantFeedback: event.payload.action_text,
          audioLevel: 0,
          mode: null,
        });
        setTimeout(() => {
          if (get().state === 'routing' || get().state === 'listening') {
            set({ state: 'idle', assistantFeedback: null });
          }
        }, 2000);
        break;

      case 'Cancelled':
        set({
          state: 'cancelled',
          audioLevel: 0,
          mode: null,
          assistantFeedback: 'Cancelled.',
        });
        setTimeout(() => {
          if (get().state === 'cancelled') {
            set({ state: 'idle', assistantFeedback: null });
          }
        }, 1500);
        break;

      case 'Error':
        set({
          state: 'error',
          error: event.payload.error,
          audioLevel: 0,
        });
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
      error: null,
    }),
}));

// Initialize Global Tauri Event Listener for Voice
if (typeof window !== 'undefined') {
  listen<VoiceEvent>('voice:event', (event) => {
    useVoiceStore.getState().handleVoiceEvent(event.payload);
  }).catch((err) => {
    console.error('Failed to attach voice:event listener:', err);
  });
}
