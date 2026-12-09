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
  Bot,
  Cat,
  FileText,
} from 'lucide-react';
import { PetCanvas } from '../pet/PetCanvas';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { PhysicalPosition } from '@tauri-apps/api/window';
import { CYBERCAT_GALLERY } from '../pet/cyberCatAssets';
import type { CyberCatState } from '../pet/cyberCatState';
import { usePetStore } from '../../stores/petStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useChatStore } from '../../stores/chatStore';
import { ttsService } from '../../services/ttsService';
import { webSpeechService } from '../../services/webSpeechService';
import { safeInvoke, isTauri } from '../../services/tauriBridge';

export const FloatingWidget: React.FC = () => {
  const { mood, interact, setMood } = usePetStore();
  const {
    state: voiceState,
    sessionType,
    lastTranscript,
    assistantFeedback,
    actionStatus,
    audioLevel,
    error: voiceError,
    startDictation,
    startAssistant,
    stopDictation,
  } = useVoiceStore();

  const [activeMode, setActiveMode] = useState<'assistant' | 'dictation'>('assistant');
  const [bubbleText, setBubbleText] = useState<string | null>(null);
  const [showBubble, setShowBubble] = useState(false);
  const [isHovered, setIsHovered] = useState(false);
  const [miniCat, setMiniCat] = useState(false);
  const [showAnimPicker, setShowAnimPicker] = useState(false);
  const [overrideClip, setOverrideClip] = useState<{ state: CyberCatState; mini: boolean; name: string } | null>(null);
  const overrideTimerRef = React.useRef<number | null>(null);
  const [isDraggingPet, setIsDraggingPet] = useState(false);
  const clickStreakRef = React.useRef<number[]>([]);

  const isListening = voiceState === 'listening';
  const isBusy = voiceState === 'transcribing' || voiceState === 'routing';

  // Reactively update speech bubble & studio-grade human neural voice
  useEffect(() => {
    if (voiceError) {
      setBubbleText(voiceError);
      setShowBubble(true);
    } else if (assistantFeedback) {
      setBubbleText(assistantFeedback);
      setShowBubble(true);
      // Speak using Edge Neural Voice (Studio Human Quality, zero subscription)
      void ttsService.speak(assistantFeedback);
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

  const { startExecution, status: execStatus, currentExecution } = useExecutionStore();

  useEffect(() => {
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
      setBubbleText(currentExecution?.goal ? `Working: ${currentExecution.goal}` : 'Working...');
      setShowBubble(true);
    } else if (execStatus === 'failed') {
      setBubbleText('Task encountered an error');
      setShowBubble(true);
    }
  }, [execStatus, currentExecution?.goal]);

  useEffect(() => {
    if (isTauri()) return; // Native Tauri uses cpal / Vosk / Whisper pipeline

    const unsubSpeech = webSpeechService.onTranscript((transcript, isFinal) => {
      setBubbleText(transcript);
      setShowBubble(true);
      if (isFinal) {
        const p = transcript.trim();
        if (p) {
          void startExecution(p);
          webSpeechService.stopListening();
        }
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
      void ttsService.speak(lastMsg.content);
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
      await safeInvoke('show_main_window');
      if (isTauri()) {
        const { emitTo } = await import('@tauri-apps/api/event');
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

  // --- Drag handling (MiniCPM desk-pet pattern, adapted to Tauri) ---
  // Pointer capture on the pet + DOCUMENT-level move/up listeners.
  // Window position follows the pointer's SCREEN coordinates (clientX is
  // window-relative and stops changing once the window follows — using it
  // was why the JS drag never accumulated movement). rAF-throttled
  // setPosition. The dragging clip starts after a 3px threshold and ends
  // exactly on release (up/cancel/lostcapture/blur).
  const dragRef = React.useRef<{
    downScreenX: number;
    downScreenY: number;
    didDrag: boolean;
    follow: {
      winX: number;
      winY: number;
      scale: number;
      setPos: ((x: number, y: number) => void) | null;
      inFlight: boolean;
      queuedX: number;
      queuedY: number;
    } | null;
    pendingX: number;
    pendingY: number;
    raf: number | null;
  } | null>(null);

  const stopDragState = React.useCallback(() => {
    const d = dragRef.current;
    if (d && d.raf !== null) cancelAnimationFrame(d.raf);
    dragRef.current = null;
    setIsDraggingPet(false);
  }, []);

  useEffect(() => {
    const onMove = (e: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      const dx = e.screenX - d.downScreenX;
      const dy = e.screenY - d.downScreenY;
      if (!d.didDrag) {
        if (Math.abs(dx) <= 3 && Math.abs(dy) <= 3) return;
        d.didDrag = true;
        setIsDraggingPet(true);
      }
      const f = d.follow;
      if (!f) return;
      d.pendingX = f.winX + dx * f.scale;
      d.pendingY = f.winY + dy * f.scale;
      if (d.raf === null) {
        d.raf = requestAnimationFrame(() => {
          d.raf = null;
          f.setPos?.(d.pendingX, d.pendingY);
        });
      }
    };
    const onUp = () => stopDragState();
    document.addEventListener('pointermove', onMove);
    document.addEventListener('pointerup', onUp);
    document.addEventListener('pointercancel', onUp);
    window.addEventListener('blur', onUp);
    return () => {
      document.removeEventListener('pointermove', onMove);
      document.removeEventListener('pointerup', onUp);
      document.removeEventListener('pointercancel', onUp);
      window.removeEventListener('blur', onUp);
    };
  }, [stopDragState]);

  const handlePetPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    setShowAnimPicker(false);
    clearOverride();
    dragRef.current = {
      downScreenX: e.screenX,
      downScreenY: e.screenY,
      didDrag: false,
      follow: null,
      pendingX: 0,
      pendingY: 0,
      raf: null,
    };
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // Synthetic events may not support capture; document listeners still apply.
    }
    if (isTauri()) {
      // Static imports above: no lazy chunk fetch hitch on first drag.
      // setPosition calls are coalesced to at most one in flight (latest
      // wins) so IPC backlog can never make the window lag or freeze.
      const win = getCurrentWebviewWindow();
      void (async () => {
        try {
          const [pos, scale] = await Promise.all([win.outerPosition(), win.scaleFactor()]);
          const d = dragRef.current;
          if (!d) return;
          d.follow = {
            winX: pos.x,
            winY: pos.y,
            scale,
            inFlight: false,
            queuedX: pos.x,
            queuedY: pos.y,
            setPos: (x, y) => {
              const f = d.follow;
              if (!f) return;
              if (f.inFlight) {
                f.queuedX = x;
                f.queuedY = y;
                return;
              }
              f.inFlight = true;
              f.queuedX = x;
              f.queuedY = y;
              win
                .setPosition(new PhysicalPosition(x, y))
                .catch(() => undefined)
                .finally(() => {
                  f.inFlight = false;
                  if (dragRef.current === d && (f.queuedX !== x || f.queuedY !== y)) {
                    f.setPos?.(f.queuedX, f.queuedY);
                  }
                });
            },
          };
        } catch {
          // Clip state still tracks release via document pointerup.
        }
      })();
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
      window.setTimeout(() => {
        if (usePetStore.getState().mood === 'annoyed') setMood('idle');
      }, 3500);
      return;
    }
    if (execStatus === 'waiting_approval') {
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
      {/* 1. Dynamic Floating Speech Bubble (Only appears when talking, listening, or on feedback) */}
      <div
        data-tauri-drag-region="false"
        style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        className={`min-h-[56px] max-h-[96px] flex items-end justify-center w-full px-2 mb-1 transition-all duration-300 ${
          showBubble && bubbleText && !isDraggingPet ? 'opacity-100 scale-100' : 'opacity-0 scale-95 pointer-events-none'
        }`}
      >
        {bubbleText && (
          <div className="relative max-w-[244px] px-3 py-2 rounded-2xl bg-[#131422]/95 border border-violet-500/40 shadow-2xl backdrop-blur-md text-[11px] text-gray-100 text-center leading-snug">
            <span className="line-clamp-3 overflow-y-auto block">{bubbleText}</span>
            {/* Speech bubble tail pointing down to pet */}
            <div className="absolute -bottom-1 left-1/2 -translate-x-1/2 w-2 h-2 bg-[#131422] border-r border-b border-violet-500/40 rotate-45" />
          </div>
        )}
      </div>

      {/* 2. Living Animated Character / Mascot (Draggable & Tap-to-Talk) */}
      <div
        onPointerDown={handlePetPointerDown}
        onLostPointerCapture={() => { if (dragRef.current?.didDrag) stopDragState(); }}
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

      {/* 3. Subtle Floating Tool Pill (Smoothly appears on hover or when listening) */}
      <div
        data-tauri-drag-region="false"
        style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        className={`mt-1 flex items-center gap-1.5 px-2.5 py-1 rounded-2xl bg-[#111220]/90 border border-violet-500/30 shadow-lg backdrop-blur-md transition-all duration-200 ${
          (isHovered || isListening || isBusy) && !isDraggingPet
            ? 'opacity-100 translate-y-0 pointer-events-auto'
            : 'opacity-0 translate-y-2 pointer-events-none'
        }`}
      >
        {/* Mode Toggle (Assistant vs Dictate) */}
        <button
          onClick={(e) => {
            e.stopPropagation();
            setActiveMode((prev) => (prev === 'assistant' ? 'dictation' : 'assistant'));
          }}
          title={`Mode: ${activeMode === 'assistant' ? 'Voice Assistant' : 'Dictation'}`}
          className={`p-1 rounded-lg text-xs transition-colors ${
            activeMode === 'assistant'
              ? 'bg-violet-600/40 text-violet-200'
              : 'bg-cyan-600/40 text-cyan-200'
          }`}
        >
          {activeMode === 'assistant' ? <Bot className="w-3.5 h-3.5" /> : <FileText className="w-3.5 h-3.5" />}
        </button>

        {/* Mini Cyber Cat toggle (compact variant of the sprite pack) */}
        <button
          onClick={(e) => {
            e.stopPropagation();
            if (overrideClip && !showAnimPicker) {
              clearOverride();
            } else {
              setShowAnimPicker((prev) => !prev);
            }
          }}
          title={overrideClip ? `Playing: ${overrideClip.name} — click for live` : 'Play Cyber Cat animations'}
          className={`p-1 rounded-lg text-xs transition-colors ${
            overrideClip || showAnimPicker
              ? 'bg-orange-600/40 text-orange-200'
              : miniCat
                ? 'bg-violet-600/40 text-violet-200'
                : 'text-gray-400 hover:text-orange-300 hover:bg-orange-600/20'
          }`}
        >
          <Cat className="w-3.5 h-3.5" />
        </button>

        {/* Quick Mic Button */}
        <button
          onClick={(e) => void handleMicToggle(e)}
          title={isListening ? 'Stop Listening' : 'Tap to Talk'}
          className={`p-1.5 rounded-xl transition-all shadow-md cursor-pointer ${
            isListening
              ? 'bg-rose-600 text-white animate-pulse shadow-rose-600/40'
              : isBusy
              ? 'bg-amber-600 text-white animate-spin'
              : 'bg-violet-600 hover:bg-violet-500 text-white shadow-violet-600/40'
          }`}
        >
          {isListening ? <MicOff className="w-3.5 h-3.5" /> : isBusy ? <Sparkles className="w-3.5 h-3.5" /> : <Mic className="w-3.5 h-3.5" />}
        </button>

        {/* Open Dashboard Button */}
        <button
          onClick={(e) => {
            e.stopPropagation();
            void handleOpenDashboard('chat');
          }}
          title="Open Dashboard"
          className="p-1 rounded-lg text-gray-400 hover:text-violet-300 hover:bg-violet-600/20 transition-colors"
        >
          <Maximize2 className="w-3.5 h-3.5" />
        </button>

        {/* Settings Button */}
        <button
          onClick={(e) => {
            e.stopPropagation();
            void handleOpenDashboard('settings');
          }}
          title="Settings"
          className="p-1 rounded-lg text-gray-400 hover:text-violet-300 hover:bg-violet-600/20 transition-colors"
        >
          <Settings className="w-3.5 h-3.5" />
        </button>

        {/* Minimize Button */}
        <button
          onClick={(e) => {
            e.stopPropagation();
            void handleMinimize();
          }}
          title="Minimize"
          className="p-1 rounded-lg text-gray-400 hover:text-rose-300 hover:bg-rose-500/20 transition-colors"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
};
