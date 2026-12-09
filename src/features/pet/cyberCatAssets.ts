// Cyber Cat sprite assets — the supplied pre-animated GIF pack
// (refrences/art/cybercat/assets, copied into src/assets/cybercat and
// recoloured blue->orange accents only; frames/timings unchanged).
// Every one of the 19 GIFs is imported and reachable from a distinct,
// semantically matching assistant trigger (see cyberCatState.ts):
//   idle (default), thinking (?) routing, conducting (baton) planning,
//   working (laptop) 1-step execution, juggling (ball) 2-step execution,
//   building (wrench) 3+ steps / replanning repair, carrying (box)
//   between-step handoff, sweeping (broom) post-cancel cleanup,
//   notification (bell) listening/approval, happy (celebration)
//   speaking/completed, error (!) failure, annoying (crossed arms)
//   repeated pokes, dragging (rope) window drag, sleeping (curled, zzz)
//   idle 30s; mini pack mirrors these in compact form.
//
// GIFs already animate (50 frames @320x320, transparent background), so the
// renderer simply swaps the <img> source per state — no hand-rolled frame
// timing, and decoding is left to the browser's image pipeline.

import type { CyberCatState } from './cyberCatState';

import annoying from '../../assets/cybercat/cybercat-annoying.gif';
import building from '../../assets/cybercat/cybercat-building.gif';
import carrying from '../../assets/cybercat/cybercat-carrying.gif';
import conducting from '../../assets/cybercat/cybercat-conducting.gif';
import dragging from '../../assets/cybercat/cybercat-dragging.gif';
import error from '../../assets/cybercat/cybercat-error.gif';
import happy from '../../assets/cybercat/cybercat-happy.gif';
import idle from '../../assets/cybercat/cybercat-idle.gif';
import juggling from '../../assets/cybercat/cybercat-juggling.gif';
import notification from '../../assets/cybercat/cybercat-notification.gif';
import sleeping from '../../assets/cybercat/cybercat-sleeping.gif';
import sweeping from '../../assets/cybercat/cybercat-sweeping.gif';
import thinking from '../../assets/cybercat/cybercat-thinking.gif';
import working from '../../assets/cybercat/cybercat-working.gif';

import miniAlert from '../../assets/cybercat/cybercat-mini-alert.gif';
import miniHappy from '../../assets/cybercat/cybercat-mini-happy.gif';
import miniIdle from '../../assets/cybercat/cybercat-mini-idle.gif';
import miniSleeping from '../../assets/cybercat/cybercat-mini-sleeping.gif';
import miniWorking from '../../assets/cybercat/cybercat-mini-working.gif';

/** The complete supplied pack, asserted by tests so an asset is never dropped. */
export const ALL_CYBERCAT_ASSETS: readonly string[] = [
  annoying,
  building,
  carrying,
  conducting,
  dragging,
  error,
  happy,
  idle,
  juggling,
  notification,
  sleeping,
  sweeping,
  thinking,
  working,
  miniAlert,
  miniHappy,
  miniIdle,
  miniSleeping,
  miniWorking,
];

/** Full-size character (the supplied theme's standard states). */
export const FULL_CYBERCAT_BY_STATE: Record<CyberCatState, string> = {
  idle,
  thinking,
  conducting,
  working,
  juggling,
  building,
  carrying,
  sweeping,
  // No dedicated listening clip exists in the pack: the alert "notification"
  // stance is the closest supplied attention pose.
  listening: notification,
  // Speaking reuses "happy" — the theme maps its "attention" state to happy.gif.
  speaking: happy,
  happy,
  approval: notification,
  recovering: sweeping,
  error,
  annoyed: annoying,
  dragging,
  sleeping,
};

/** Mini character (compact variant of every base state). */
export const MINI_CYBERCAT_BY_STATE: Record<CyberCatState, string> = {
  idle: miniIdle,
  thinking: miniWorking,
  conducting: miniWorking,
  working: miniWorking,
  juggling: miniWorking,
  building: miniWorking,
  carrying: miniWorking,
  sweeping: miniWorking,
  listening: miniAlert,
  speaking: miniHappy,
  happy: miniHappy,
  approval: miniAlert,
  recovering: miniWorking,
  error: miniAlert,
  annoyed: miniAlert,
  dragging: miniIdle,
  sleeping: miniSleeping,
};

export function cyberCatAsset(state: CyberCatState, mini: boolean): string {
  return mini ? MINI_CYBERCAT_BY_STATE[state] : FULL_CYBERCAT_BY_STATE[state];
}

let preloadStarted = false;

/** Every GIF in the supplied pack with what it depicts and when Dex shows
 *  it. Used by the Settings gallery so all artwork is visible in-app. */
export const CYBERCAT_GALLERY: readonly { src: string; name: string; trigger: string }[] = [
  { src: idle, name: 'idle', trigger: 'Default resting state' },
  { src: thinking, name: 'thinking', trigger: 'Routing / transcribing / received' },
  { src: conducting, name: 'conducting', trigger: 'Planning a task' },
  { src: working, name: 'working', trigger: 'Executing a 1-step task' },
  { src: juggling, name: 'juggling', trigger: 'Executing a 2-step task' },
  { src: building, name: 'building', trigger: 'Executing 3+ steps / replanning repair' },
  { src: carrying, name: 'carrying', trigger: 'Between steps / just completed' },
  { src: sweeping, name: 'sweeping', trigger: 'Just cancelled (cleanup)' },
  { src: notification, name: 'notification', trigger: 'Listening / approval needed' },
  { src: happy, name: 'happy', trigger: 'Speaking / celebrating completion' },
  { src: error, name: 'error', trigger: 'Task failed / error' },
  { src: annoying, name: 'annoying', trigger: 'Poked repeatedly' },
  { src: dragging, name: 'dragging', trigger: 'Being dragged around the desktop' },
  { src: sleeping, name: 'sleeping', trigger: 'Idle for 30s' },
  { src: miniIdle, name: 'mini-idle', trigger: 'Mini variant — idle (sidebar)' },
  { src: miniWorking, name: 'mini-working', trigger: 'Mini variant — thinking/working' },
  { src: miniAlert, name: 'mini-alert', trigger: 'Mini variant — listening/approval/error' },
  { src: miniHappy, name: 'mini-happy', trigger: 'Mini variant — speaking/completed' },
  { src: miniSleeping, name: 'mini-sleeping', trigger: 'Mini variant — idle 30s' },
];

/** Decode every clip once so state swaps are instant (no reload flicker
 *  when the assistant state changes mid-conversation). */
export function preloadCyberCatAssets(): void {
  if (preloadStarted || typeof Image === 'undefined') return;
  preloadStarted = true;
  for (const src of ALL_CYBERCAT_ASSETS) {
    const img = new Image();
    img.src = src;
  }
}
