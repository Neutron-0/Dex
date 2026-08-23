// Dex Main Application Root

import React, { useEffect } from 'react';
import { AppLayout } from './layout/AppLayout';
import { tauriService } from './services/tauri';
import { useExecutionStore } from './stores/executionStore';
import { useChatStore } from './stores/chatStore';
import { useGraphStore } from './stores/graphStore';
import { usePetStore } from './stores/petStore';
import { ExecutionEvent } from './types/execution';

export const App: React.FC = () => {
  const processExecutionEvent = useExecutionStore((s) => s.processEvent);
  const processChatEvent = useChatStore((s) => s.processEvent);
  const processGraphEvent = useGraphStore((s) => s.processEvent);
  const processPetEvent = usePetStore((s) => s.processEvent);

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

  return <AppLayout />;
};

export default App;
