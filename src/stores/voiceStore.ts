//! Voice Store — Reactive Projection of Voice Subsystem State

import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { DictationMode, VoiceEvent, VoiceLatencyMetrics, VoiceState } from '../types/voice';

interface VoiceStoreState {
  state: VoiceState;
  mode: DictationMode | null;
  sessionId: string | null;
  audioLevel: number;
  db: number;
  lastTranscript: string | null;
  lastMetrics: VoiceLatencyMetrics | null;
  error: string | null;

  // Actions
  startDictation: (mode?: DictationMode) => Promise<void>;
  stopDictation: () => Promise<void>;
  cancelDictation: () => Promise<void>;
  handleVoiceEvent: (event: VoiceEvent) => void;
  reset: () => void;
}

export const useVoiceStore = create<VoiceStoreState>((set, get) => ({
  state: 'idle',
  mode: null,
  sessionId: null,
  audioLevel: 0,
  db: -100,
  lastTranscript: null,
  lastMetrics: null,
  error: null,

  startDictation: async (mode = 'push_to_talk') => {
    try {
      set({ error: null, mode });
      const sessionId = await invoke<string>('start_dictation', { mode });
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

  handleVoiceEvent: (event: VoiceEvent) => {
    switch (event.type) {
      case 'RecordingStarted':
        set({
          state: 'listening',
          sessionId: event.payload.session_id,
          mode: event.payload.mode,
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
          state: 'transcribing',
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

      case 'Cancelled':
        set({
          state: 'cancelled',
          audioLevel: 0,
          mode: null,
        });
        setTimeout(() => {
          if (get().state === 'cancelled') {
            set({ state: 'idle' });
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
      sessionId: null,
      audioLevel: 0,
      db: -100,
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
