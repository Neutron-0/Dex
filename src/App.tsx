// Dex Main Application Root

import React, { useState, useEffect, Suspense, lazy } from 'react';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { tauriService } from './services/tauri';
import { safeListen, isTauri } from './services/tauriBridge';
import { useExecutionStore } from './stores/executionStore';
import { useChatStore } from './stores/chatStore';
import { useGraphStore } from './stores/graphStore';
import { usePetStore } from './stores/petStore';
import { useVoiceStore } from './stores/voiceStore';
import { useOnboardingStore } from './stores/onboardingStore';
import { useProactiveStore } from './stores/proactiveStore';
import { useThemeStore } from './stores/themeStore';
import { ExecutionEvent } from './types/execution';
import { dismissPetBootSurface } from './features/widget/petBootSurface';

const AppLayout = lazy(() => import('./layout/AppLayout').then((m) => ({ default: m.AppLayout })));
const DictationHUD = lazy(() => import('./features/voice/DictationHUD').then((m) => ({ default: m.DictationHUD })));
const FloatingWidget = lazy(() => import('./features/widget/FloatingWidget').then((m) => ({ default: m.FloatingWidget })));
const SomOverlay = lazy(() => import('./features/som/SomOverlay').then((m) => ({ default: m.SomOverlay })));
const SummonWindow = lazy(() => import('./features/summon/SummonWindow').then((m) => ({ default: m.SummonWindow })));

export const App: React.FC = () => {
  const [windowLabel, setWindowLabel] = useState<string>('widget');
  const [isReady, setIsReady] = useState<boolean>(false);

  const processExecutionEvent = useExecutionStore((s) => s.processEvent);
  const processChatEvent = useChatStore((s) => s.processEvent);
  const processGraphEvent = useGraphStore((s) => s.processEvent);
  const processPetEvent = usePetStore((s) => s.processEvent);
  const fetchStatus = useOnboardingStore((s) => s.fetchStatus);
  const fetchPetState = useProactiveStore((s) => s.fetchPetState);
  const initThemeListener = useThemeStore((s) => s.initThemeListener);

  useEffect(() => initThemeListener(), [initThemeListener]);

  // Window Identity Detection (Floating Widget vs Full Dashboard)
  useEffect(() => {
    const detectWindow = async () => {
      if (isTauri()) {
        try {
          const win = getCurrentWebviewWindow();
          setWindowLabel(win.label);
          if (win.label === 'widget') {
            document.documentElement.classList.add('widget-window');
            document.body.classList.add('widget-window');
            document.documentElement.classList.remove('overlay-window');
            document.body.classList.remove('overlay-window');
          } else if (win.label === 'overlay') {
            document.documentElement.classList.add('overlay-window');
            document.body.classList.add('overlay-window');
            document.documentElement.classList.remove('widget-window');
            document.body.classList.remove('widget-window');
          } else {
            document.documentElement.classList.remove('widget-window');
            document.body.classList.remove('widget-window');
            document.documentElement.classList.remove('overlay-window');
            document.body.classList.remove('overlay-window');
            // Never leave the pet stand-in on a dashboard/overlay window
            // (PetCanvas dismisses it itself inside the widget window).
            dismissPetBootSurface();
          }
        } catch (e) {
          console.warn('Failed to get current window label:', e);
          // Default to the dashboard, never the widget: a detection failure
          // previously left the main window permanently showing the pet.
          setWindowLabel('main');
          dismissPetBootSurface();
        }
      } else {
        const params = new URLSearchParams(window.location.search);
        const requested = params.get('window') || 'main';
        setWindowLabel(requested);
        if (requested === 'widget') {
          document.documentElement.classList.add('widget-window');
          document.body.classList.add('widget-window');
        } else if (requested === 'overlay') {
          document.documentElement.classList.add('overlay-window');
          document.body.classList.add('overlay-window');
        }
        if (requested !== 'widget') dismissPetBootSurface();
      }
      setIsReady(true);
    };

    void detectWindow();
  }, []);

  // Centralized app initialization to prevent race conditions and redundant IPC calls
  useEffect(() => {
    const initializeApp = async () => {
      try {
        await Promise.all([
          fetchStatus(),
          fetchPetState(),
        ]);
      } catch (error) {
        console.error('Failed to initialize app:', error);
      }
      if (import.meta.env.DEV && typeof window !== 'undefined') {
        const preview = new URLSearchParams(window.location.search).get('preview');
        if (preview) {
          const { applyDevPreviewState } = await import('./services/previewFixtures.dev');
          applyDevPreviewState(preview);
        }
      }
    };

    void initializeApp();
  }, [fetchStatus, fetchPetState]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    const setupListener = async () => {
      try {
        unlisten = await tauriService.onExecutionEvent((event: ExecutionEvent) => {
          // Demux the authoritative event into all reactive projections
          processExecutionEvent(event);
          processChatEvent(event);
          processGraphEvent(event);
          processPetEvent(event);
        });
        // Unmounted (incl. StrictMode double-mount) while subscribing:
        // tear down immediately instead of leaking a duplicate listener.
        if (cancelled && unlisten) unlisten();
      } catch (err) {
        console.warn('Tauri event listener not initialized (running in web browser preview mode):', err);
      }
    };

    setupListener();

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, [processExecutionEvent, processChatEvent, processGraphEvent, processPetEvent]);

  // System-wide Native Global Hotkey Listener (F8 / F9 / Alt+V / Alt+A from anywhere in Windows)
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    const setupHotkeyListener = async () => {
      // ONLY the widget window owns voice toggling. The backend broadcasts
      // hotkey:trigger to every window; unguarded, widget+main+overlay each
      // invoked start/stop on the shared pipeline and raced each other.
      if (isTauri()) {
        try {
          if (getCurrentWebviewWindow().label !== 'widget') return;
        } catch {
          return;
        }
      }
      if (cancelled) return;
      try {
        unlisten = await safeListen<string>('hotkey:trigger', (event) => {
          const action = event.payload;
          const {
            state: currentVoiceState,
            sessionType: currentSessionType,
            startDictation,
            startAssistant,
            stopDictation,
          } = useVoiceStore.getState();

          if (action === 'dictation') {
            if (currentVoiceState === 'listening' && currentSessionType === 'dictation') {
              void stopDictation();
            } else {
              void startDictation('toggle');
            }
          } else if (action === 'assistant') {
            if (currentVoiceState === 'listening' && currentSessionType === 'assistant') {
              void stopDictation();
            } else {
              void startAssistant('toggle');
            }
          }
        });
        if (cancelled && unlisten) unlisten();
      } catch (err) {
        console.warn('Failed to register global hotkey listener:', err);
      }
    };

    void setupHotkeyListener();

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  // Window Focus Fallback Keyboard Shortcuts (browser preview only — in the
  // desktop build the native global hotkey broadcast above is the single
  // toggle path; a per-window F8 handler here double-toggled when the
  // dashboard itself had focus. Escape-cancel remains active everywhere.)
  // F8 / Alt+V: Dictation Toggle
  // F9 / Alt+A / Ctrl+Shift+A: Voice Assistant Toggle
  // Escape: Cancel active voice/execution
  useEffect(() => {
    const browserPreview = !isTauri();
    const handleKeyDown = (e: KeyboardEvent) => {
      const {
        state: currentVoiceState,
        sessionType: currentSessionType,
        startDictation,
        startAssistant,
        stopDictation,
        cancelDictation,
      } = useVoiceStore.getState();

      if (browserPreview && (e.key === 'F8' || (e.altKey && e.key.toLowerCase() === 'v'))) {
        e.preventDefault();
        if (currentVoiceState === 'listening' && currentSessionType === 'dictation') {
          void stopDictation();
        } else {
          void startDictation('toggle');
        }
      } else if (
        browserPreview &&
        (e.key === 'F9' ||
        (e.altKey && e.key.toLowerCase() === 'a') ||
        (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'a'))
      ) {
        e.preventDefault();
        if (currentVoiceState === 'listening' && currentSessionType === 'assistant') {
          void stopDictation();
        } else {
          void startAssistant('toggle');
        }
      } else if (e.key === 'Escape') {
        // Priority: reject a pending approval, then cancel voice, then
        // stop a running execution. Previously Esc did nothing to a
        // running agent loop (comment claimed otherwise) — the user had
        // to hunt for the Stop button in the Chat transcript.
        const approval = useChatStore.getState().approvalDialog;
        if (approval?.isOpen) {
          e.preventDefault();
          // Reject the *captured* execution, and never let a rejected
          // promise escape as an unhandled rejection.
          void useExecutionStore
            .getState()
            .approveStep(approval.executionId, approval.stepId, false)
            .catch(() => undefined);
        } else if (
          currentVoiceState === 'listening' ||
          currentVoiceState === 'transcribing' ||
          currentVoiceState === 'routing'
        ) {
          e.preventDefault();
          void cancelDictation();
        } else if (useExecutionStore.getState().isExecuting) {
          e.preventDefault();
          void useExecutionStore.getState().cancelExecution();
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, []);

  // Don't flash/mount the wrong window tree before detection resolves
  // (the initial 'widget' default previously mounted it in every window).
  if (!isReady) {
    return null;
  }

  if (windowLabel === 'widget') {
    return (
      <div className="w-full h-full flex items-center justify-center bg-transparent overflow-hidden">
        <Suspense fallback={null}>
          <FloatingWidget />
        </Suspense>
      </div>
    );
  }

  if (windowLabel === 'overlay') {
    return (
      <div className="w-screen h-screen bg-transparent pointer-events-none overflow-hidden select-none">
        <Suspense fallback={null}>
          <SomOverlay />
        </Suspense>
      </div>
    );
  }

  if (windowLabel === 'summon') {
    return (
      <Suspense fallback={null}>
        <SummonWindow />
      </Suspense>
    );
  }

  // SomOverlay mounts only in the dedicated overlay window (above).
  // DictationHUD must not mount inside `main` because AppLayout already
  // renders the shared ActivityLine in its header, and a fixed bottom-right
  // overlay covers the Chat composer Send button.
  return (
    <Suspense fallback={null}>
      <AppLayout />
    </Suspense>
  );
};

export default App;
