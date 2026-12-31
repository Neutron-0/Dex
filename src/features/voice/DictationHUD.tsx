// Non-Focus-Stealing Overlay Strip
// Thin wrapper over the shared ActivityLine so listening, thinking, acting,
// approval, and dictation look and behave identically across all three surfaces.

import React, { useEffect } from 'react';
import { ActivityLine } from '../../components/ActivityLine';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';

export const DictationHUD: React.FC = () => {
  const voiceState = useVoiceStore((s) => s.state);
  const reset = useVoiceStore((s) => s.reset);
  const execStatus = useExecutionStore((s) => s.status);

  useEffect(() => {
    if (voiceState !== 'cancelled' && voiceState !== 'error') return;
    const t = window.setTimeout(() => reset(), voiceState === 'cancelled' ? 1600 : 4000);
    return () => window.clearTimeout(t);
  }, [voiceState, reset]);

  const showForExec =
    execStatus === 'planning' ||
    execStatus === 'executing' ||
    execStatus === 'observing' ||
    execStatus === 'waiting_approval';

  if (voiceState === 'idle' && !showForExec) {
    return null;
  }

  return (
    <div className="fixed bottom-4 right-4 z-40 pointer-events-none">
      <div className="pointer-events-auto min-w-[300px] max-w-[480px]">
        <ActivityLine
          surface="overlay"
          onDismiss={voiceState === 'error' || voiceState === 'cancelled' ? reset : undefined}
        />
      </div>
    </div>
  );
};
