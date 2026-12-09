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
import { resolveCyberCatState } from './cyberCatState';
import { cyberCatAsset, preloadCyberCatAssets } from './cyberCatAssets';

interface PetCanvasProps {
  size?: number;
  className?: string;
  interactive?: boolean;
  /** Mini variant of the Cyber Cat pack (compact presentation). */
  mini?: boolean;
  /** True while the user is dragging the pet window. */
  dragging?: boolean;
}

/** Idle this long with no interaction -> sleeping clip (theme: 20s relaxed, 60s sleep; 30s keeps it reachable in normal use). */
const SLEEP_AFTER_MS = 30_000;

export const PetCanvas: React.FC<PetCanvasProps> = ({
  size = 140,
  className = '',
  interactive = true,
  mini = false,
  dragging = false,
}) => {
  const { mood, interact, lastInteraction } = usePetStore();
  const { state: voiceState } = useVoiceStore();
  const execStatus = useExecutionStore((s) => s.status);
  const stepCount = useExecutionStore((s) => s.currentExecution?.steps?.length ?? 0);
  const completedStepCount = useExecutionStore(
    (s) => s.currentExecution?.steps?.filter((st) => st.status === 'success').length ?? 0
  );
  const [isSpeakingTts, setIsSpeakingTts] = useState<boolean>(false);
  const [idleTooLong, setIdleTooLong] = useState<boolean>(false);
  const [recentlyCompleted, setRecentlyCompleted] = useState<boolean>(false);
  const [recentlyCancelled, setRecentlyCancelled] = useState<boolean>(false);
  const bootDismissedRef = useRef(false);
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
    recentlyCompleted,
    recentlyCancelled,
  });

  const src = cyberCatAsset(state, mini);

  const handleImgLoad = () => {
    // First real Cyber Cat frame is on screen: the boot stand-in can go.
    if (!bootDismissedRef.current) {
      bootDismissedRef.current = true;
      dismissPetBootSurface();
    }
  };

  return (
    <div
      onClick={interactive ? interact : undefined}
      className={`relative inline-flex items-center justify-center cursor-pointer transition-transform duration-200 hover:scale-105 active:scale-95 select-none ${className}`}
      title={`Dex — Cyber Cat (${state})`}
    >
      <img
        src={src}
        alt="Dex, the Cyber Cat assistant"
        draggable={false}
        width={size}
        height={size}
        onLoad={handleImgLoad}
        className="drop-shadow-lg pointer-events-none"
        style={{ width: size, height: size, objectFit: 'contain', imageRendering: 'pixelated' }}
      />
    </div>
  );
};
