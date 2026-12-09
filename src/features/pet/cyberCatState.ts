// Cyber Cat animation-state resolution (pure logic, no asset imports so it
// can be unit-tested under Node).
//
// Every GIF in the supplied pack has a distinct, reachable trigger here
// (verified against the frames themselves):
//   idle       standing idle                       -> default idle
//   thinking   "?" pondering                       -> routing/transcribing/received
//   conducting baton orchestration                 -> planning (any plan size)
//   working    typing on laptop                    -> executing a 1-step plan
//   juggling   juggling a ball (multi-tasking)     -> executing a 2-step plan
//   building   wrench repair work                  -> executing 3+ steps, replanning
//   carrying   carrying a box                      -> between steps / just completed
//   sweeping   sweeping the floor                  -> just cancelled (cleanup)
//   notification bell overhead                     -> listening / approval needed
//   happy      arms-up celebration                 -> speaking / completed
//   error      "!" alert                           -> failed / error mood
//   annoying   arms crossed, grumpy                -> poked repeatedly
//   dragging   hanging from the dragged rope       -> window being dragged
//   sleeping   curled up, "z"                      -> idle 30s (mini: mini-sleeping)
// Mini variants mirror these in the compact presentation (sidebar + toggle):
//   mini-idle, mini-working (laptop), mini-alert ("!" peek), mini-happy
//   (hearts), mini-sleeping.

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
  /** Steps already succeeded in the active plan (carrying result between steps). */
  completedStepCount?: number;
  /** Seconds spent in the current executing phase (long work escalates tiers). */
  executingSecs?: number;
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
  // sweeping: cleanup after cancellation. (The frontend store never sets a
  // bare 'recovering' status, so cancellation is the reachable trigger.)
  if (execStatus === 'recovering' || recentlyCancelled) return 'sweeping';
  // building: wrench-in-hand repair work — replanning after a failed step,
  // plus the heavy tier below (executing a 3+ step plan).
  if (execStatus === 'replanning') return 'building';
  // carrying: verification phase, between-step result handoff (a step has
  // succeeded and more remain), or the brief post-completion beat.
  const completedSteps = input.completedStepCount ?? 0;
  if (execStatus === 'verifying' || execStatus === 'observing' || execStatus === 'deciding' || recentlyCompleted) {
    return 'carrying';
  }

  if (execStatus === 'planning' || execStatus === 'received' || execStatus === 'understanding') {
    // Orchestrating from the moment the task lands (baton) — the planner
    // LLM call that follows is part of conducting, so the clip dwells for
    // the whole planning window instead of flashing by.
    return 'conducting';
  }

  if (execStatus === 'executing' || execStatus === 'observing' || execStatus === 'deciding') {
    // Carrying a finished step's result into the next one.
    if (completedSteps >= 1 && completedSteps < stepCount) return 'carrying';
    // Heavy tiers: plan size OR elapsed time (planner often compresses to a
    // single long step; sustained work escalates working -> juggling ->
    // building so every work clip is reachable in normal use).
    const secs = input.executingSecs ?? 0;
    if (stepCount >= 3 || secs >= 20) return 'building';
    if (stepCount >= 2 || secs >= 6) return 'juggling';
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
