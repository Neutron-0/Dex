// Cyber Cat animation-state resolution (pure logic, no asset imports so it
// can be unit-tested under Node).
//
// The supplied Cyber Cat GIF pack ships 19 pre-animated states. There is no
// dedicated "listening" or "speaking" clip, so those two assistant states
// reuse the closest supplied animations (documented in cyberCatAssets.ts):
// listening -> notification (alert/attention), speaking -> happy (the theme's
// own "attention" mapping). Every other state maps 1:1 to its GIF.

export type CyberCatState =
  | 'idle'
  | 'thinking'
  | 'conducting'
  | 'working'
  | 'juggling'
  | 'building'
  | 'carrying'
  | 'sweeping'
  | 'listening'
  | 'speaking'
  | 'approval'
  | 'recovering'
  | 'happy'
  | 'error'
  | 'annoyed'
  | 'dragging'
  | 'sleeping';

export interface CyberCatStateInput {
  voiceState: string;
  execStatus: string;
  mood: string;
  isSpeaking: boolean;
  isDragging: boolean;
  /** True after the configured idle timeout with no interaction. */
  isSleeping: boolean;
  /** Number of steps in the active execution plan (0 when none). */
  stepCount: number;
  /** Execution reached `completed` within the last ~1.8s (carrying the result). */
  recentlyCompleted?: boolean;
  /** Execution was cancelled within the last ~4s (cleaning up). */
  recentlyCancelled?: boolean;
}

/**
 * Map the real assistant stores (voice, execution, pet mood, TTS) onto a
 * Cyber Cat animation state. Priority order is deliberate: physical
 * interaction (dragging) and failures outrank everything; approval outranks
 * background work so the user never misses it; execution phase
 * (planning -> working tiers -> verifying -> recovering) outranks voice and
 * transient moods so rapid events don't flicker the character.
 */
export function resolveCyberCatState(input: CyberCatStateInput): CyberCatState {
  const { voiceState, execStatus, mood, isSpeaking, isDragging, isSleeping, stepCount } = input;
  const recentlyCompleted = input.recentlyCompleted ?? false;
  const recentlyCancelled = input.recentlyCancelled ?? false;

  if (isDragging) return 'dragging';
  if (mood === 'error' || execStatus === 'failed') return 'error';
  if (mood === 'annoyed') return 'annoyed';
  if (execStatus === 'waiting_approval') return 'approval';
  // sweeping: recovery work, replanning after a failed step, or the cleanup
  // moment right after a cancellation. (The frontend store never sets a
  // bare 'recovering' status, so these are the reachable triggers.)
  if (execStatus === 'recovering' || execStatus === 'replanning' || recentlyCancelled) return 'sweeping';
  // carrying: verification phase, or the brief moment after completion while
  // Dex carries the result back before celebrating.
  if (execStatus === 'verifying' || execStatus === 'observing' || execStatus === 'deciding' || recentlyCompleted) {
    return 'carrying';
  }

  if (execStatus === 'planning' || execStatus === 'understanding' || execStatus === 'received') {
    return stepCount >= 2 ? 'conducting' : 'thinking';
  }

  if (execStatus === 'executing' || execStatus === 'observing' || execStatus === 'deciding') {
    if (stepCount >= 3) return 'building';
    if (stepCount === 2) return 'juggling';
    return 'working';
  }

  if (voiceState === 'routing' || voiceState === 'transcribing') return 'thinking';
  if (voiceState === 'listening') return 'listening';
  if (isSpeaking || mood === 'speaking') return 'speaking';
  if (mood === 'happy' || execStatus === 'completed') return 'happy';
  if (mood === 'thinking') return 'thinking';
  if (mood === 'working') return 'working';
  if (mood === 'sleeping' || isSleeping) return 'sleeping';

  return 'idle';
}
