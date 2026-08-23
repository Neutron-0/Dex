// Dex Main Application Root

import React, { useEffect } from 'react';
import { AppLayout } from './layout/AppLayout';
import { DictationHUD } from './features/voice/DictationHUD';
import { tauriService } from './services/tauri';
import { useExecutionStore } from './stores/executionStore';
import { useChatStore } from './stores/chatStore';
import { useGraphStore } from './stores/graphStore';
import { usePetStore } from './stores/petStore';
import { useVoiceStore } from './stores/voiceStore';
import { ExecutionEvent } from './types/execution';

export const App: React.FC = () => {
  const processExecutionEvent = useExecutionStore((s) => s.processEvent);
  const processChatEvent = useChatStore((s) => s.processEvent);
  const processGraphEvent = useGraphStore((s) => s.processEvent);
  const processPetEvent = usePetStore((s) => s.processEvent);
  const {
    state: voiceState,
    sessionType,
    startDictation,
    startAssistant,
    stopDictation,
    cancelDictation,
  } = useVoiceStore();

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const setupListener = async () => {
      try {
        unlisten = await tauriService.onExecutionEvent((event: ExecutionEvent) => {
          // Demux the authoritative event into all reactive projections
          processExecutionEvent(event);
          processChatEvent(event);
          processGraphEvent(event);
          processPetEvent(event);
        });
      } catch (err) {
        console.warn('Tauri event listener not initialized (running in web browser preview mode):', err);
      }
    };

    setupListener();

    return () => {
      if (unlisten) unlisten();
    };
  }, [processExecutionEvent, processChatEvent, processGraphEvent, processPetEvent]);

  // Global Keyboard Shortcuts
  // F8 / Alt+V: Dictation Toggle
  // F9 / Ctrl+Shift+A: Voice Assistant Toggle
  // Escape: Cancel active voice/execution
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'F8' || (e.altKey && e.key.toLowerCase() === 'v')) {
        e.preventDefault();
        if (voiceState === 'listening' && sessionType === 'dictation') {
          void stopDictation();
        } else {
          void startDictation('toggle');
        }
      } else if (e.key === 'F9' || (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'a')) {
        e.preventDefault();
        if (voiceState === 'listening' && sessionType === 'assistant') {
          void stopDictation();
        } else {
          void startAssistant('toggle');
        }
      } else if (e.key === 'Escape' && (voiceState === 'listening' || voiceState === 'transcribing' || voiceState === 'routing')) {
        e.preventDefault();
        void cancelDictation();
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [voiceState, sessionType, startDictation, startAssistant, stopDictation, cancelDictation]);

  return (
    <>
      <AppLayout />
      <DictationHUD />
    </>
  );
};

export default App;
