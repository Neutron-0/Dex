// Pet Store — Living Presence Projection

import { create } from 'zustand';
import { ExecutionEvent } from '../types/execution';

export type PetMood =
  | 'idle'
  | 'thinking'
  | 'working'
  | 'happy'
  | 'annoyed'
  | 'speaking'
  | 'sleeping'
  | 'error';

// Generation-guarded mood reset: a stale timer from an earlier happy/error
// episode must not idle-out a newer episode of the same mood.
let moodIdleTimer: ReturnType<typeof setTimeout> | null = null;
let moodIdleGen = 0;
function scheduleIdleAfter(
  getMood: () => PetMood,
  setMood: (mood: PetMood) => void,
  expected: PetMood,
  ms: number
) {
  const gen = ++moodIdleGen;
  if (moodIdleTimer) clearTimeout(moodIdleTimer);
  moodIdleTimer = setTimeout(() => {
    if (gen === moodIdleGen && getMood() === expected) setMood('idle');
  }, ms);
}

interface PetStoreState {
  mood: PetMood;
  scale: number;
  lastInteraction: number;
  bobPhase: number;
  
  setMood: (mood: PetMood) => void;
  interact: () => void;
  processEvent: (event: ExecutionEvent) => void;
}

export const usePetStore = create<PetStoreState>((set, get) => ({
  mood: 'idle',
  scale: 1.0,
  lastInteraction: Date.now(),
  bobPhase: 0,

  setMood: (mood: PetMood) => set({ mood }),

  interact: () => {
    const currentMood = get().mood;
    if (currentMood === 'idle' || currentMood === 'sleeping') {
      set({ mood: 'happy', lastInteraction: Date.now() });
      scheduleIdleAfter(() => get().mood, (m) => set({ mood: m }), 'happy', 3000);
    }
  },

  processEvent: (event: ExecutionEvent) => {
    const { type } = event;
    switch (type) {
      case 'ExecutionStarted':
      case 'PlanCreated':
      case 'PlanUpdated':
        set({ mood: 'thinking' });
        break;

      case 'StepStarted':
      case 'ToolCalled':
        set({ mood: 'working' });
        break;

      case 'ApprovalRequested':
        set({ mood: 'thinking' });
        break;

      case 'StepFailed':
      case 'ExecutionFailed':
        set({ mood: 'error' });
        scheduleIdleAfter(() => get().mood, (m) => set({ mood: m }), 'error', 4000);
        break;

      case 'ExecutionCompleted':
        set({ mood: 'happy' });
        scheduleIdleAfter(() => get().mood, (m) => set({ mood: m }), 'happy', 3500);
        break;

      case 'ExecutionCancelled':
      case 'ExecutionPaused':
        set({ mood: 'idle' });
        break;
    }
  },
}));
