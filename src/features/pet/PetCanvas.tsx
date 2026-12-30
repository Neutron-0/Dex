// Cyber Cat companion renderer.
//
// Replaces the old hand-drawn canvas wisp with the supplied pre-animated
// Cyber Cat GIF pack. The active clip is derived from the real assistant
// stores (voice, execution, pet mood, TTS) via resolveCyberCatState — there
// is no separate fake animation state. The GIFs animate themselves, so this
// component only swaps the image source when the assistant state changes,
// and dismisses the index.html boot stand-in once the first real frame has
// loaded (no transparent gap during startup).

import React, { useEffect, useRef, useState } from 'react';
import { usePetStore } from '../../stores/petStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';
import { ttsService } from '../../services/ttsService';
import { dismissPetBootSurface } from '../widget/petBootSurface';
import { resolveCyberCatState, type CyberCatState } from './cyberCatState';
import { cyberCatAsset, preloadCyberCatAssets, CYBERCAT_MINI_PEEK } from './cyberCatAssets';
import { useThemeStore } from '../../stores/themeStore';

interface PetCanvasProps {
  size?: number;
  className?: string;
  interactive?: boolean;
  /** Mini variant of the Cyber Cat pack (compact presentation). */
  mini?: boolean;
  /** True while the user is dragging the pet window. */
  dragging?: boolean;
  /** Manual override from the animation picker: forces this clip. */
  forcedState?: CyberCatState | null;
  /** Variant for the forced clip. */
  forcedMini?: boolean;
  /** Which screen edge the window is docked against (physics poses). */
  edgeSide?: 'left' | 'right' | 'bottom' | 'top' | null;
  /** Notified whenever the displayed clip changes (sleep docking etc.). */
  onShownStateChange?: (state: CyberCatState) => void;
}

/** Idle this long with no interaction -> sleeping clip (theme: 20s relaxed, 60s sleep; 30s keeps it reachable in normal use). */
const SLEEP_AFTER_MS = 30_000;

/**
 * Work-phase clips hold for at least this long so they are actually seen
 * during fast executions (planning can flash by in <1s when the model is
 * quick). Reactive states (dragging, listening, error, approval,
 * annoyed, cancelled-cleanup) always switch immediately.
 */
const MIN_HOLD_MS = 1800;
const HELD_STATES = new Set(['thinking', 'conducting', 'working', 'juggling', 'building', 'carrying']);

export const PetCanvas: React.FC<PetCanvasProps> = ({
  size = 140,
  className = '',
  interactive = true,
  mini = false,
  dragging = false,
  forcedState = null,
  forcedMini = false,
  edgeSide = null,
  onShownStateChange,
}) => {
  const mood = usePetStore((s) => s.mood);
  const interact = usePetStore((s) => s.interact);
  const lastInteraction = usePetStore((s) => s.lastInteraction);
  const voiceState = useVoiceStore((s) => s.state);
  const execStatus = useExecutionStore((s) => s.status);
  const stepCount = useExecutionStore((s) => s.currentExecution?.steps?.length ?? 0);
  const completedStepCount = useExecutionStore(
    (s) => s.currentExecution?.steps?.filter((st) => st.status === 'success').length ?? 0
  );
  const [isSpeakingTts, setIsSpeakingTts] = useState<boolean>(false);
  const [idleTooLong, setIdleTooLong] = useState<boolean>(false);
  const [recentlyCompleted, setRecentlyCompleted] = useState<boolean>(false);
  const [recentlyCancelled, setRecentlyCancelled] = useState<boolean>(false);
  const [executingSecs, setExecutingSecs] = useState<number>(0);
  const bootDismissedRef = useRef(false);
  // Fallback: if neither load nor error fires (stalled asset), do not
  // leave the boot stand-in up forever.
  useEffect(() => {
    const timer = window.setTimeout(() => {
      if (!bootDismissedRef.current) {
        bootDismissedRef.current = true;
        dismissPetBootSurface();
      }
    }, 4000);
    return () => window.clearTimeout(timer);
  }, []);
  const prevExecStatusRef = useRef(execStatus);

  // Brief post-execution beats so carrying/sweeping clips actually appear:
  // completed -> carrying the result (~1.8s), cancelled -> sweeping up (~4s).
  useEffect(() => {
    const prev = prevExecStatusRef.current;
    prevExecStatusRef.current = execStatus;
    if (prev === execStatus) return;
    if (execStatus === 'completed') {
      setRecentlyCompleted(true);
      const t = window.setTimeout(() => setRecentlyCompleted(false), 1800);
      return () => window.clearTimeout(t);
    }
    if (execStatus === 'cancelled') {
      setRecentlyCancelled(true);
      const t = window.setTimeout(() => setRecentlyCancelled(false), 4000);
      return () => window.clearTimeout(t);
    }
    return undefined;
  }, [execStatus]);

  // Seconds spent continuously in `executing` (drives juggling/building tiers).
  useEffect(() => {
    if (execStatus !== 'executing') {
      setExecutingSecs(0);
      return undefined;
    }
    const startedAt = Date.now();
    const timer = window.setInterval(() => {
      setExecutingSecs(Math.floor((Date.now() - startedAt) / 1000));
    }, 1000);
    return () => window.clearInterval(timer);
  }, [execStatus]);

  useEffect(() => {
    preloadCyberCatAssets();
  }, []);

  useEffect(() => {
    const unsubSpeak = ttsService.onSpeakingChange((speaking) => {
      setIsSpeakingTts(speaking);
    });
    return () => {
      unsubSpeak();
    };
  }, []);

  useEffect(() => {
    const check = () => {
      const idle = Date.now() - lastInteraction > SLEEP_AFTER_MS;
      setIdleTooLong((prev) => (prev === idle ? prev : idle));
    };
    check();
    const timer = window.setInterval(check, 5000);
    return () => window.clearInterval(timer);
  }, [lastInteraction]);

  const state = resolveCyberCatState({
    voiceState,
    execStatus,
    mood,
    isSpeaking: isSpeakingTts,
    isDragging: dragging,
    isSleeping: idleTooLong,
    stepCount,
    completedStepCount,
    executingSecs,
    recentlyCompleted,
    recentlyCancelled,
  });

  // Minimum dwell for work-phase clips (see HELD_STATES above). Latest
  // state wins when the hold expires, so a phase that races past still
  // lands on the correct current clip instead of a stale queued one.
  const [displayState, setDisplayState] = useState(state);
  const displaySinceRef = useRef(Date.now());
  const pendingStateRef = useRef(state);
  useEffect(() => {
    pendingStateRef.current = state;
    if (state === displayState) return;
    // Only defer held->held transitions. Reactive states (dragging,
    // listening, error, approval, annoyed, sweeping, sleeping, speaking,
    // happy, idle) always switch immediately, in both directions.
    if (!HELD_STATES.has(displayState) || !HELD_STATES.has(state)) {
      setDisplayState(state);
      displaySinceRef.current = Date.now();
      return;
    }
    const elapsed = Date.now() - displaySinceRef.current;
    if (elapsed >= MIN_HOLD_MS) {
      setDisplayState(state);
      displaySinceRef.current = Date.now();
      return;
    }
    const timer = window.setTimeout(() => {
      setDisplayState(pendingStateRef.current);
      displaySinceRef.current = Date.now();
    }, MIN_HOLD_MS - elapsed);
    return () => window.clearTimeout(timer);
  }, [state, displayState]);

  const shownState = forcedState ?? displayState;

  useEffect(() => {
    onShownStateChange?.(shownState);
  }, [shownState, onShownStateChange]);

  // Edge physics: at a left/right screen edge the cat peeks in from the
  // side (mini-alert pose, shifted toward the edge, mirrored on the right);
  // at the bottom it settles onto the taskbar.
  const sidePeek =
    !forcedState &&
    (edgeSide === 'left' || edgeSide === 'right') &&
    (shownState === 'idle' || shownState === 'thinking' || shownState === 'listening');
  const src = sidePeek ? CYBERCAT_MINI_PEEK : cyberCatAsset(shownState, forcedState ? forcedMini : mini);
  // Peek direction: the cat always faces INWARD (opposite the edge it
  // clings to). The peek asset faces left natively, so the left edge
  // mirrors it (face right) and the right edge uses it as-is (face left).
  const edgeTransform =
    edgeSide === 'left'
      ? 'translateX(-16%) scaleX(-1)'
      : edgeSide === 'right'
        ? 'translateX(16%)'
        : edgeSide === 'bottom' && (shownState === 'sleeping' || shownState === 'idle')
          ? 'translateY(58%)'
          : edgeSide === 'bottom'
            ? 'translateY(8%)'
            : undefined;

  const storeReducedMotion = useThemeStore((s) => s.reducedMotion);
  const osReducedMotion =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const reducedMotion = storeReducedMotion || osReducedMotion;
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);

  const drawStaticFrame = (img: HTMLImageElement | null) => {
    if (!img || !img.complete || !canvasRef.current) return;
    const ctx = canvasRef.current.getContext('2d');
    if (ctx) {
      ctx.clearRect(0, 0, size, size);
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(img, 0, 0, size, size);
    }
  };

  useEffect(() => {
    if (reducedMotion) {
      drawStaticFrame(imgRef.current);
    }
  }, [reducedMotion, src, size]);

  const handleImgLoad = (e: React.SyntheticEvent<HTMLImageElement>) => {
    if (!bootDismissedRef.current) {
      bootDismissedRef.current = true;
      dismissPetBootSurface();
    }
    if (reducedMotion) {
      drawStaticFrame(e.currentTarget);
    }
  };

  const handleImgError = () => {
    if (!bootDismissedRef.current) {
      bootDismissedRef.current = true;
      dismissPetBootSurface();
    }
  };

  return (
    <div
      onClick={interactive ? interact : undefined}
      className={`relative inline-flex items-center justify-center ${interactive ? 'cursor-pointer transition-transform duration-200 hover:scale-105 active:scale-95' : ''} select-none ${className}`}
      title={`Dex — Cyber Cat (${shownState})`}
    >
      <img
        ref={imgRef}
        src={src}
        alt="Dex, the Cyber Cat assistant"
        draggable={false}
        width={size}
        height={size}
        onLoad={handleImgLoad}
        onError={handleImgError}
        className={`drop-shadow-lg pointer-events-none ${reducedMotion ? 'hidden' : ''} ${dragging ? '!drop-shadow-none' : ''}`}
        style={{
          width: size,
          height: size,
          objectFit: 'contain',
          imageRendering: 'pixelated',
          transform: edgeTransform,
          transition: 'transform 0.35s ease',
        }}
      />
      {reducedMotion && (
        <canvas
          ref={canvasRef}
          role="img"
          width={size}
          height={size}
          aria-label="Dex, the Cyber Cat assistant"
          className="pointer-events-none"
          style={{
            width: size,
            height: size,
            imageRendering: 'pixelated',
            transform: edgeTransform,
          }}
        />
      )}
    </div>
  );
};
