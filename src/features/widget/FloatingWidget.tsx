// Pure Floating Desktop Assistant Companion
// Completely transparent, frameless pet overlay inspired by desktop AI companions.
// Only the animated character floats on the desktop. No card boxes or window frames.

import React, { useState, useEffect } from 'react';
import {
  Mic,
  MicOff,
  Maximize2,
  Settings,
  Sparkles,
  Minus,
  Square,
  Bot,
  Cat,
  FileText,
} from 'lucide-react';
import { PetCanvas } from '../pet/PetCanvas';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { emitTo } from '@tauri-apps/api/event';
import { PhysicalPosition } from '@tauri-apps/api/window';
import { CYBERCAT_GALLERY } from '../pet/cyberCatAssets';
import type { CyberCatState } from '../pet/cyberCatState';
import { usePetStore } from '../../stores/petStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useChatStore } from '../../stores/chatStore';
import { ttsService } from '../../services/ttsService';
import { webSpeechService } from '../../services/webSpeechService';
import { safeInvoke, isTauri, listenOwned } from '../../services/tauriBridge';

export const FloatingWidget: React.FC = () => {
  const mood = usePetStore((s) => s.mood);
  const interact = usePetStore((s) => s.interact);
  const setMood = usePetStore((s) => s.setMood);
  const voiceState = useVoiceStore((s) => s.state);
  const sessionType = useVoiceStore((s) => s.sessionType);
  const lastTranscript = useVoiceStore((s) => s.lastTranscript);
  const assistantFeedback = useVoiceStore((s) => s.assistantFeedback);
  const actionStatus = useVoiceStore((s) => s.actionStatus);
  const audioLevel = useVoiceStore((s) => s.audioLevel);
  const voiceError = useVoiceStore((s) => s.error);
  const startDictation = useVoiceStore((s) => s.startDictation);
  const startAssistant = useVoiceStore((s) => s.startAssistant);
  const stopDictation = useVoiceStore((s) => s.stopDictation);

  const [activeMode, setActiveMode] = useState<'assistant' | 'dictation'>('assistant');
  const [bubbleText, setBubbleText] = useState<string | null>(null);
  const [showBubble, setShowBubble] = useState(false);
  const [isHovered, setIsHovered] = useState(false);
  const [miniCat, setMiniCat] = useState(false);
  const [showAnimPicker, setShowAnimPicker] = useState(false);
  const [overrideClip, setOverrideClip] = useState<{ state: CyberCatState; mini: boolean; name: string } | null>(null);
  const overrideTimerRef = React.useRef<number | null>(null);
  const annoyedTimerRef = React.useRef<number | null>(null);
  const [isDraggingPet, setIsDraggingPet] = useState(false);
  const [wakeMuted, setWakeMuted] = useState(false);
  const clickStreakRef = React.useRef<number[]>([]);

  useEffect(() => {
    void safeInvoke<{ enabled: boolean; muted: boolean }>('get_wake_word_status')
      .then((s) => setWakeMuted(Boolean(s?.muted)))
      .catch(() => {});
    void listenOwned<boolean>('widget:wake-mute', 'voice:wake-mute-toggled', (ev) => {
      setWakeMuted(Boolean(ev.payload));
    });
  }, []);

  const execStatusForLabel = useExecutionStore((s) => s.status);
  const assistantStateLabel = React.useMemo(() => {
    if (execStatusForLabel === 'waiting_approval') return 'Awaiting approval';
    if (voiceState === 'listening') return 'Listening';
    if (voiceState === 'transcribing' || voiceState === 'routing' || execStatusForLabel === 'planning') return 'Thinking';
    if (execStatusForLabel === 'executing' || execStatusForLabel === 'observing' || execStatusForLabel === 'recovering') return 'Acting';
    if (mood === 'speaking') return 'Speaking';
    return 'Idle';
  }, [execStatusForLabel, voiceState, mood]);

  // Clear widget timers on unmount (override clip + annoyed mood).
  React.useEffect(() => {
    return () => {
      if (overrideTimerRef.current !== null) window.clearTimeout(overrideTimerRef.current);
      if (annoyedTimerRef.current !== null) window.clearTimeout(annoyedTimerRef.current);
    };
  }, []);

  const isListening = voiceState === 'listening';
  const isBusy = voiceState === 'transcribing' || voiceState === 'routing';

  // Speak each distinct response once: voice feedback (assistantFeedback)
  // and the completed chat message usually carry the same text; speaking
  // both (and re-speaking on transcript-dep effect re-runs) doubled audio.
  const lastSpokenRef = React.useRef<{ text: string; at: number } | null>(null);
  const speakOnce = React.useCallback((text: string) => {
    const now = Date.now();
    const last = lastSpokenRef.current;
    if (last && last.text === text && now - last.at < 3000) return;
    lastSpokenRef.current = { text, at: now };
    void ttsService.speak(text).catch(() => {});
  }, []);

  // Reactively update speech bubble & studio-grade human neural voice
  useEffect(() => {
    if (voiceError) {
      setBubbleText(voiceError);
      setShowBubble(true);
      speakOnce(voiceError);
    } else if (assistantFeedback) {
      setBubbleText(assistantFeedback);
      setShowBubble(true);
      // Speak using Edge Neural Voice (Studio Human Quality, zero subscription)
      speakOnce(assistantFeedback);
      const timer = setTimeout(() => setShowBubble(false), 8000);
      return () => clearTimeout(timer);
    } else if (actionStatus) {
      // Progress narration while working: shown, never spoken.
      setBubbleText(actionStatus);
      setShowBubble(true);
    } else if (isListening) {
      ttsService.stop(); // Acoustic echo cancellation / barge-in
      setBubbleText(lastTranscript || (activeMode === 'assistant' ? 'Listening...' : 'Dictating...'));
      setShowBubble(true);
    } else if (isBusy) {
      setBubbleText('Thinking...');
      setShowBubble(true);
    } else {
      // Auto-hide bubble when idle after a short delay
      const timer = setTimeout(() => setShowBubble(false), 2000);
      return () => clearTimeout(timer);
    }
  }, [voiceError, assistantFeedback, actionStatus, isListening, isBusy, lastTranscript, activeMode]);

  const startExecution = useExecutionStore((s) => s.startExecution);
  const execStatus = useExecutionStore((s) => s.status);
  const currentGoal = useExecutionStore((s) => s.currentExecution?.goal);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);
  const isExecActive =
    execStatus === 'executing' ||
    execStatus === 'planning' ||
    execStatus === 'waiting_approval' ||
    execStatus === 'recovering' ||
    execStatus === 'verifying';

  useEffect(() => {
    // Voice errors own the bubble while present (this effect is declared
    // later and would otherwise overwrite them in the same commit).
    if (voiceError) return;
    if (execStatus === 'waiting_approval') {
      setBubbleText('Approval required — click to open Dex');
      setShowBubble(true);
    } else if (execStatus === 'recovering') {
      setBubbleText('Recovering from UI/tool error...');
      setShowBubble(true);
    } else if (execStatus === 'verifying') {
      setBubbleText('Verifying result...');
      setShowBubble(true);
    } else if (execStatus === 'executing' || execStatus === 'planning') {
      setBubbleText(currentGoal ? `Working: ${currentGoal}` : 'Working...');
      setShowBubble(true);
    } else if (execStatus === 'failed') {
      setBubbleText('Task encountered an error');
      setShowBubble(true);
      // Auto-hide: a permanent error bubble outlived its run.
      const timer = setTimeout(() => setShowBubble(false), 4000);
      return () => clearTimeout(timer);
    } else if (execStatus === 'cancelled') {
      // Clear any stuck "Working:…" bubble from the cancelled run.
      setShowBubble(false);
    } else if (execStatus === 'completed') {
      const timer = setTimeout(() => setShowBubble(false), 8000);
      return () => clearTimeout(timer);
    }
  }, [execStatus, currentGoal, voiceError]);

  useEffect(() => {
    if (isTauri()) return; // Native Tauri uses cpal / Vosk / Whisper pipeline

    const unsubSpeech = webSpeechService.onTranscript((transcript, isFinal) => {
      setBubbleText(transcript);
      setShowBubble(true);
      if (isFinal) {
        const p = transcript.trim();
        if (!p) return;
        // Busy guard (same contract as ChatView): without it the backend
        // single-actuator refusal was swallowed silently and the spoken
        // task was lost with no feedback.
        if (useExecutionStore.getState().isExecuting) {
          setBubbleText('Already working on a task — try again when it finishes.');
          webSpeechService.stopListening();
          return;
        }
        void startExecution(p).catch(() => {});
        webSpeechService.stopListening();
      }
    });

    return () => unsubSpeech();
  }, [startExecution]);

  const messages = useChatStore((s) => s.messages);
  const lastMsg = messages[messages.length - 1];

  useEffect(() => {
    if (lastMsg && lastMsg.role === 'assistant' && lastMsg.status === 'completed' && lastMsg.content) {
      setBubbleText(lastMsg.content);
      setShowBubble(true);
      speakOnce(lastMsg.content);
      const timer = setTimeout(() => setShowBubble(false), 8000);
      return () => clearTimeout(timer);
    }
  }, [lastMsg?.id, lastMsg?.content, lastMsg?.status]);

  const handlePetClick = async () => {
    interact();
    if (isListening) {
      await stopDictation();
      if (!isTauri()) webSpeechService.stopListening();
    } else {
      if (activeMode === 'assistant') {
        await startAssistant('toggle');
      } else {
        await startDictation('toggle');
      }
      if (!isTauri() && webSpeechService.isSupported()) {
        webSpeechService.startListening();
      }
    }
  };

  const handleMicToggle = async (e: React.MouseEvent) => {
    e.stopPropagation();
    if (isListening) {
      await stopDictation();
      if (!isTauri()) webSpeechService.stopListening();
    } else {
      if (activeMode === 'assistant') {
        await startAssistant('toggle');
      } else {
        await startDictation('toggle');
      }
      if (!isTauri() && webSpeechService.isSupported()) {
        webSpeechService.startListening();
      }
    }
  };

  const handleOpenDashboard = async (tab: string = 'chat') => {
    try {
      await safeInvoke('show_main_window', { tab });
      if (isTauri()) {
        await emitTo('main', 'dex:navigate-tab', tab);
      } else {
        window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: tab }));
      }
    } catch (err) {
      console.warn('Failed to show main window:', err);
    }
  };

  const clearOverride = React.useCallback(() => {
    setOverrideClip(null);
    if (overrideTimerRef.current !== null) {
      window.clearTimeout(overrideTimerRef.current);
      overrideTimerRef.current = null;
    }
  }, []);

  /** Play a chosen clip on the pet (animation picker). Auto-resumes live
   *  state after 12s; dragging the pet or pressing Live cancels sooner. */
  const playClip = (clip: (typeof CYBERCAT_GALLERY)[number]) => {
    setOverrideClip({ state: clip.state, mini: clip.mini, name: clip.name });
    setShowAnimPicker(false);
    if (overrideTimerRef.current !== null) window.clearTimeout(overrideTimerRef.current);
    overrideTimerRef.current = window.setTimeout(() => setOverrideClip(null), 12000);
  };

  const handleMinimize = async () => {
    try {
      await safeInvoke('hide_pet_window');
    } catch (err) {
      console.warn('Failed to hide widget window:', err);
    }
  };

  interface PetGeometry {
    x: number; y: number; width: number; height: number;
    work_x: number; work_y: number; work_w: number; work_h: number;
  }
  const fetchGeometry = React.useCallback(async (): Promise<PetGeometry | null> => {
    if (!isTauri()) return null;
    try {
      return await safeInvoke<PetGeometry>('pet_window_geometry');
    } catch {
      return null;
    }
  }, []);

  // --- Edge physics: which screen edge is the pet docked against? ---
  type EdgeSide = 'left' | 'right' | 'bottom' | 'top' | null;
  const [edgeSide, setEdgeSide] = useState<EdgeSide>(null);
  const [petShownState, setPetShownState] = useState<CyberCatState>('idle');

  const refreshEdge = React.useCallback(async () => {
    const g = await fetchGeometry();
    if (!g) return;
    try {
      const SNAP = 6;
      const atLeft = g.x <= g.work_x + SNAP;
      const atRight = g.x + g.width >= g.work_x + g.work_w - SNAP;
      const atBottom = g.y + g.height >= g.work_y + g.work_h - SNAP;
      const atTop = g.y <= g.work_y + SNAP;
      // Corners: sleeping settles onto the taskbar (bottom wins); otherwise
      // the nearest vertical edge pose wins.
      if (petShownState === 'sleeping' && atBottom) setEdgeSide('bottom');
      else if (atLeft) setEdgeSide('left');
      else if (atRight) setEdgeSide('right');
      else if (atBottom) setEdgeSide('bottom');
      else if (atTop) setEdgeSide('top');
      else setEdgeSide(null);
    } catch {
      // Window APIs unavailable (browser preview): no edge poses.
    }
  }, [petShownState, fetchGeometry]);

  useEffect(() => {
    void refreshEdge();
    if (!isTauri()) return;
    let cancelled = false;
    let unlistenMove: (() => void) | undefined;
    let unlistenScale: (() => void) | undefined;
    try {
      const win = getCurrentWebviewWindow();
      void win.onMoved(() => {
        if (!cancelled) void refreshEdge();
      }).then((fn) => {
        if (cancelled) fn();
        else unlistenMove = fn;
      });
      void win.onScaleChanged(() => {
        if (!cancelled) void refreshEdge();
      }).then((fn) => {
        if (cancelled) fn();
        else unlistenScale = fn;
      });
    } catch {
      // Non-fatal in preview/non-Tauri contexts.
    }
    return () => {
      cancelled = true;
      if (unlistenMove) unlistenMove();
      if (unlistenScale) unlistenScale();
    };
  }, [refreshEdge]);

  /** Magnetic snap: if a drag ends near an edge, settle flush against it. */
  const snapToEdgeIfNear = React.useCallback(async () => {
    if (!isTauri()) return;
    const gen = dragGenRef.current;
    const g = await fetchGeometry();
    if (!g) return;
    // A new drag started while fetching geometry: never yank the window.
    if (gen !== dragGenRef.current) return;
    try {
      const win = getCurrentWebviewWindow();
      const THRESHOLD = 24;
      const candidates = [
        { side: 'left' as const, d: g.x - g.work_x, x: g.work_x, y: g.y },
        { side: 'right' as const, d: g.work_x + g.work_w - (g.x + g.width), x: g.work_x + g.work_w - g.width, y: g.y },
        { side: 'bottom' as const, d: g.work_y + g.work_h - (g.y + g.height), x: g.x, y: g.work_y + g.work_h - g.height },
        { side: 'top' as const, d: g.y - g.work_y, x: g.x, y: g.work_y },
      ].sort((a, b) => a.d - b.d);
      const nearest = candidates[0];
      if (nearest && nearest.d >= 0 && nearest.d < THRESHOLD) {
        await win.setPosition(new PhysicalPosition(nearest.x, nearest.y));
        setEdgeSide(nearest.side);
      } else {
        await refreshEdge();
      }
    } catch {
      // Non-fatal.
    }
  }, [refreshEdge, fetchGeometry]);

  // Sleep physics: when the cat falls asleep it settles onto the taskbar
  // (bottom of the work area) instead of floating mid-screen.
  const sleepDockedRef = React.useRef(false);
  // Live mirror of petShownState for async callbacks (sleep-dock geometry
  // fetch must abort if the pet woke while the IPC was in flight).
  const petShownStateRef = React.useRef(petShownState);
  React.useEffect(() => {
    petShownStateRef.current = petShownState;
  }, [petShownState]);
  useEffect(() => {
    if (petShownState !== 'sleeping') {
      sleepDockedRef.current = false;
      return;
    }
    if (sleepDockedRef.current || !isTauri()) return;
    sleepDockedRef.current = true;
    const genAtStart = dragGenRef.current;
    void (async () => {
      const g = await fetchGeometry();
      if (!g) return;
      // The user grabbed the pet (or it woke by mood — no drag involved)
      // while geometry was in flight: don't yank the window to the
      // taskbar under their cursor / while awake.
      if (dragGenRef.current !== genAtStart) return;
      if (petShownStateRef.current !== 'sleeping') return;
      try {
        const win = getCurrentWebviewWindow();
        const x = Math.min(Math.max(g.x, g.work_x), g.work_x + g.work_w - g.width);
        const y = g.work_y + g.work_h - g.height;
        if (g.y !== y || g.x !== x) {
          await win.setPosition(new PhysicalPosition(x, y));
        }
        setEdgeSide('bottom');
      } catch {
        // Non-fatal: cat sleeps wherever it is.
      }
    })();
  }, [petShownState]);

  // --- Drag handling (MiniCPM desk-pet pattern, adapted to Tauri) ---
  // Renderer owns input + clip state; a backend thread owns window
  // movement (polls the global cursor, SetWindowPos) — see
  // pet_window::start_pet_drag. JS sends only start/stop, so there is no
  // per-frame IPC to lag or freeze. Clip starts after a 3px threshold and
  // ends exactly on release (document up/cancel/blur or lost capture).
  const dragRef = React.useRef<{
    pointerId: number;
    downScreenX: number;
    downScreenY: number;
    didDrag: boolean;
    started: boolean;
  } | null>(null);
  // Incremented on every pointerdown; in-flight snap operations compare
  // against it and abort if a new drag has begun.
  const dragGenRef = React.useRef(0);

  const stopDragState = React.useCallback(() => {
    const d = dragRef.current;
    if (d?.started) {
      // Retry once: a rejected pet_drag_end would leave the backend
      // cursor-polling drag thread moving the window forever.
      void safeInvoke('pet_drag_end').catch(() => {
        void safeInvoke('pet_drag_end').catch(() => {});
      });
    }
    const wasDrag = d?.didDrag ?? false;
    dragRef.current = null;
    setIsDraggingPet(false);
    if (wasDrag) void snapToEdgeIfNear();
  }, [snapToEdgeIfNear]);

  useEffect(() => {
    const onMove = (e: PointerEvent) => {
      const d = dragRef.current;
      if (!d || d.didDrag || e.pointerId !== d.pointerId) return;
      const dx = e.screenX - d.downScreenX;
      const dy = e.screenY - d.downScreenY;
      if (Math.abs(dx) <= 3 && Math.abs(dy) <= 3) return;
      d.didDrag = true;
      setIsDraggingPet(true);
      if (isTauri() && !d.started) {
        d.started = true;
        void safeInvoke('pet_drag_start').catch(() => {
          // Backend drag never started: allow retry on a later move
          // instead of believing the thread is running.
          if (dragRef.current === d) d.started = false;
        });
      }
    };
    const onUp = (e: PointerEvent) => {
      const d = dragRef.current;
      if (d && e.pointerId !== d.pointerId) return;
      stopDragState();
    };
    const onBlur = () => stopDragState();
    document.addEventListener('pointermove', onMove);
    document.addEventListener('pointerup', onUp);
    document.addEventListener('pointercancel', onUp);
    window.addEventListener('blur', onBlur);
    return () => {
      document.removeEventListener('pointermove', onMove);
      document.removeEventListener('pointerup', onUp);
      document.removeEventListener('pointercancel', onUp);
      window.removeEventListener('blur', onBlur);
    };
  }, [stopDragState]);

  const handlePetPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0 || !e.isPrimary || dragRef.current) return;
    dragGenRef.current += 1;
    setShowAnimPicker(false);
    clearOverride();
    dragRef.current = {
      pointerId: e.pointerId,
      downScreenX: e.screenX,
      downScreenY: e.screenY,
      didDrag: false,
      started: false,
    };
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // Synthetic events may not support capture; document listeners still apply.
    }
  };

  const handlePetPointerUp = () => {
    const wasDrag = dragRef.current?.didDrag ?? false;
    stopDragState();
    if (wasDrag) return;
    // Poking the cat repeatedly annoys it (supplied "annoying" reaction,
    // theme duration 3.5s) instead of toggling voice three times.
    const now = Date.now();
    clickStreakRef.current = [...clickStreakRef.current.filter((t) => now - t < 2500), now];
    if (clickStreakRef.current.length >= 3) {
      clickStreakRef.current = [];
      setMood('annoyed');
      if (annoyedTimerRef.current !== null) window.clearTimeout(annoyedTimerRef.current);
      annoyedTimerRef.current = window.setTimeout(() => {
        annoyedTimerRef.current = null;
        if (usePetStore.getState().mood === 'annoyed') setMood('idle');
      }, 3500);
      return;
    }
    if (execStatus === 'waiting_approval' || isExecActive) {
      // Never start a voice session on top of a running execution:
      // open the dashboard where pause/stop live instead.
      void handleOpenDashboard('chat');
    } else {
      void handlePetClick();
    }
  };

  return (
    <div
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
      className="w-[260px] h-[320px] select-none flex flex-col items-center justify-center relative bg-transparent overflow-hidden"
    >
      {/* 1. Status & Dynamic Floating Speech Bubble */}
      <div className="flex items-center gap-1.5 mb-1">
        <span className="px-2.5 py-0.5 rounded-full bg-[var(--bg-surface)]/95 border border-[var(--border-subtle)] text-[11px] font-medium text-[var(--text-primary)] shadow-[var(--shadow-sm)]">
          {assistantStateLabel}
        </span>
        {wakeMuted && (
          <button
            type="button"
            aria-label="Unmute wake word"
            onClick={(e) => {
              e.stopPropagation();
              void safeInvoke<boolean>('toggle_wake_word_mute').then((m) => setWakeMuted(Boolean(m))).catch(() => {});
            }}
            title="Wake word muted (click or press Ctrl+Shift+M to unmute)"
            className="px-2 py-0.5 rounded-full bg-[var(--error)] text-white text-[10px] font-semibold flex items-center gap-1 shadow cursor-pointer"
          >
            <MicOff className="w-2.5 h-2.5" /> MUTED
          </button>
        )}
      </div>
      {showBubble && bubbleText && !isDraggingPet && (
        <div
          data-tauri-drag-region="false"
          style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
          className="max-h-[88px] flex items-end justify-center w-full px-2 mb-1.5"
        >
          <div className="relative max-w-[244px] px-3 py-2 rounded-[var(--radius-lg)] bg-[var(--bg-surface)]/95 border border-[var(--accent-border)] shadow-[var(--shadow-md)] backdrop-blur-md text-xs text-[var(--text-primary)] text-center leading-snug">
            <span className="line-clamp-3 overflow-y-auto block">{bubbleText}</span>
            <div className="absolute -bottom-1 left-1/2 -translate-x-1/2 w-2 h-2 bg-[var(--bg-surface)] border-r border-b border-[var(--accent-border)] rotate-45" />
          </div>
        </div>
      )}

      {/* 2. Living Animated Character / Mascot (Draggable & Tap-to-Talk) */}
      <div
        onPointerDown={handlePetPointerDown}
        onLostPointerCapture={() => {
          const d = dragRef.current;
          if (!d) return;
          if (d.didDrag) {
            stopDragState();
          } else {
            // Non-drag capture loss: clear the stale drag so the isPrimary/
            // existing-drag guard can't block the next press forever.
            dragRef.current = null;
          }
        }}
        onPointerUp={handlePetPointerUp}
        className={`relative flex items-center justify-center my-1 group ${isDraggingPet ? 'cursor-grabbing' : 'cursor-move'}`}
        title="Tap Dex to talk or drag to move!"
      >
        {/* Ambient reactive glow behind pet */}
        {isListening ? (
          <div
            className="absolute rounded-full border-2 border-rose-500/50 animate-ping pointer-events-none"
            style={{
              width: `${120 + audioLevel * 70}px`,
              height: `${120 + audioLevel * 70}px`,
            }}
          />
        ) : (
          <div className="absolute w-28 h-28 rounded-full bg-violet-600/25 blur-xl pointer-events-none group-hover:bg-violet-600/40 transition-colors" />
        )}

        {/* Mascot Canvas */}
        <div className="relative transform transition-transform group-hover:scale-110 active:scale-95 drop-shadow-[0_10px_20px_rgba(147,51,234,0.35)]">
          <PetCanvas
            size={135}
            interactive={false}
            mini={miniCat}
            dragging={isDraggingPet}
            forcedState={overrideClip?.state ?? null}
            forcedMini={overrideClip?.mini ?? false}
            edgeSide={edgeSide}
            onShownStateChange={setPetShownState}
          />
        </div>
      </div>

      {/* Animation picker: play any of the 19 Cyber Cat clips on demand */}
      {showAnimPicker && (
        <div
          data-tauri-drag-region="false"
          style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
          className="absolute inset-x-1.5 bottom-12 z-30 rounded-2xl bg-[#111220]/95 border border-orange-500/40 shadow-2xl backdrop-blur-md p-2"
          onPointerDown={(e) => e.stopPropagation()}
        >
          <div className="flex items-center justify-between px-1 pb-1.5">
            <span className="text-[9px] font-semibold text-orange-200">Play animation</span>
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  setMiniCat((prev) => !prev);
                }}
                title="Toggle mini variant for live state"
                className={`px-1.5 py-0.5 rounded-md text-[9px] font-medium ${
                  miniCat ? 'bg-violet-600/50 text-violet-100' : 'bg-[#24263a] text-gray-400'
                }`}
              >
                Mini
              </button>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  clearOverride();
                  setShowAnimPicker(false);
                }}
                className="px-1.5 py-0.5 rounded-md text-[9px] font-medium bg-[#24263a] text-gray-300 hover:text-white"
              >
                Live
              </button>
            </div>
          </div>
          <div className="grid grid-cols-5 gap-1">
            {CYBERCAT_GALLERY.map((clip) => (
              <button
                key={clip.name}
                type="button"
                title={`${clip.name} — ${clip.trigger}`}
                onClick={(e) => {
                  e.stopPropagation();
                  playClip(clip);
                }}
                className={`flex flex-col items-center justify-center p-1 rounded-lg transition-colors ${
                  overrideClip?.name === clip.name
                    ? 'bg-orange-600/30 border border-orange-400/60'
                    : 'hover:bg-orange-600/15 border border-transparent'
                }`}
              >
                <img src={clip.src} alt={`Cyber Cat ${clip.name}`} className="w-8 h-8 object-contain" draggable={false} />
                <span className="text-[7px] leading-tight text-gray-300 truncate max-w-full">{clip.name}</span>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* 3. Subtle Floating Tool Pill (Appears on hover, focus-within, or when active) */}
      <div
        data-tauri-drag-region="false"
        style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        className={`mt-1 flex items-center gap-1 px-2 py-1 rounded-[var(--radius-lg)] bg-[var(--bg-surface)]/95 border border-[var(--border-subtle)] shadow-[var(--shadow-md)] backdrop-blur-md transition-all duration-200 focus-within:opacity-100 focus-within:translate-y-0 focus-within:pointer-events-auto ${
          (isHovered || isListening || isBusy || isExecActive) && !isDraggingPet
            ? 'opacity-100 translate-y-0 pointer-events-auto'
            : 'opacity-0 translate-y-2 pointer-events-none'
        }`}
      >
        {isExecActive && (
          <button
            type="button"
            aria-label="Stop Dex execution"
            onClick={(e) => {
              e.stopPropagation();
              void cancelExecution();
            }}
            title="Stop Dex execution"
            className="w-7 h-7 flex items-center justify-center rounded-[var(--radius-sm)] bg-[var(--error)] text-white shadow-sm transition-colors cursor-pointer"
          >
            <Square className="w-3.5 h-3.5" />
          </button>
        )}
        {/* Mode Toggle (Assistant vs Dictate) */}
        <button
          type="button"
          aria-label={`Switch voice mode (current: ${activeMode === 'assistant' ? 'Voice Assistant' : 'Dictation'})`}
          onClick={(e) => {
            e.stopPropagation();
            setActiveMode((prev) => (prev === 'assistant' ? 'dictation' : 'assistant'));
          }}
          title={`Mode: ${activeMode === 'assistant' ? 'Voice Assistant' : 'Dictation'}`}
          className={`w-7 h-7 flex items-center justify-center rounded-[var(--radius-sm)] text-xs transition-colors cursor-pointer ${
            activeMode === 'assistant'
              ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
              : 'bg-[var(--info-soft)] text-[var(--info)]'
          }`}
        >
          {activeMode === 'assistant' ? <Bot className="w-3.5 h-3.5" /> : <FileText className="w-3.5 h-3.5" />}
        </button>

        {/* Mini Cyber Cat toggle */}
        <button
          type="button"
          aria-label={overrideClip ? 'Return to live Cyber Cat state' : 'Open Cyber Cat animations'}
          onClick={(e) => {
            e.stopPropagation();
            if (overrideClip && !showAnimPicker) {
              clearOverride();
            } else {
              setShowAnimPicker((prev) => !prev);
            }
          }}
          title={overrideClip ? `Playing: ${overrideClip.name} — click for live` : 'Play Cyber Cat animations'}
          className={`w-7 h-7 flex items-center justify-center rounded-[var(--radius-sm)] text-xs transition-colors cursor-pointer ${
            overrideClip || showAnimPicker
              ? 'bg-[var(--warning-soft)] text-[var(--warning)]'
              : miniCat
                ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]'
          }`}
        >
          <Cat className="w-3.5 h-3.5" />
        </button>

        {/* Quick Mic Button */}
        <button
          type="button"
          aria-label={isListening ? 'Stop Listening' : 'Tap to Talk'}
          onClick={(e) => void handleMicToggle(e)}
          title={isListening ? 'Stop Listening' : 'Tap to Talk'}
          className={`w-7 h-7 flex items-center justify-center rounded-[var(--radius-md)] transition-all shadow-sm cursor-pointer ${
            isListening
              ? 'bg-[var(--error)] text-white animate-pulse'
              : isBusy
              ? 'bg-[var(--warning)] text-white'
              : 'bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[var(--accent-fg)]'
          }`}
        >
          {isListening ? <MicOff className="w-3.5 h-3.5" /> : isBusy ? <Sparkles className="w-3.5 h-3.5" /> : <Mic className="w-3.5 h-3.5" />}
        </button>

        {/* Open Dashboard Button */}
        <button
          type="button"
          aria-label="Open Dashboard"
          onClick={(e) => {
            e.stopPropagation();
            void handleOpenDashboard('chat');
          }}
          title="Open Dashboard"
          className="w-7 h-7 flex items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
        >
          <Maximize2 className="w-3.5 h-3.5" />
        </button>

        {/* Settings Button */}
        <button
          type="button"
          aria-label="Open Settings"
          onClick={(e) => {
            e.stopPropagation();
            void handleOpenDashboard('settings');
          }}
          title="Settings"
          className="w-7 h-7 flex items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
        >
          <Settings className="w-3.5 h-3.5" />
        </button>

        {/* Minimize Button */}
        <button
          type="button"
          aria-label="Minimize companion"
          onClick={(e) => {
            e.stopPropagation();
            void handleMinimize();
          }}
          title="Minimize"
          className="w-7 h-7 flex items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:text-[var(--error)] hover:bg-[var(--error-soft)] transition-colors cursor-pointer"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
};
