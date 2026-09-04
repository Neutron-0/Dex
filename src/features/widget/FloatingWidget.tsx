// Floating Desktop Assistant Widget
// Compact, transparent, draggable companion inspired by desktop AI pets.

import React, { useState, useEffect } from 'react';
import {
  Mic,
  MicOff,
  Maximize2,
  Settings,
  Sparkles,
  Volume2,
  Bot,
  FileText,
  X,
  Minus,
} from 'lucide-react';
import { PetCanvas } from '../pet/PetCanvas';
import { usePetStore } from '../../stores/petStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { safeInvoke } from '../../services/tauriBridge';

export const FloatingWidget: React.FC = () => {
  const { mood, interact } = usePetStore();
  const {
    state: voiceState,
    sessionType,
    lastTranscript,
    assistantFeedback,
    audioLevel,
    error: voiceError,
    startDictation,
    startAssistant,
    stopDictation,
    cancelDictation,
  } = useVoiceStore();

  const [activeMode, setActiveMode] = useState<'assistant' | 'dictation'>('assistant');
  const [bubbleDismissed, setBubbleDismissed] = useState(false);

  // Auto-clear bubble dismissed when new message arrives
  useEffect(() => {
    if (lastTranscript || assistantFeedback) {
      setBubbleDismissed(false);
    }
  }, [lastTranscript, assistantFeedback]);

  const isListening = voiceState === 'listening';
  const isBusy = voiceState === 'transcribing' || voiceState === 'routing';

  const handleMicToggle = async () => {
    if (isListening) {
      await stopDictation();
    } else {
      if (activeMode === 'assistant') {
        await startAssistant('toggle');
      } else {
        await startDictation('toggle');
      }
    }
  };

  const handlePetClick = async () => {
    interact();
    if (isListening) {
      await stopDictation();
    } else {
      await startAssistant('toggle');
    }
  };

  const handleOpenDashboard = async (tab: string = 'chat') => {
    try {
      await safeInvoke('show_main_window');
      window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: tab }));
    } catch (err) {
      console.warn('Failed to show main window:', err);
    }
  };

  const handleMinimize = async () => {
    try {
      const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      await getCurrentWebviewWindow().minimize();
    } catch (err) {
      console.warn('Failed to minimize widget window:', err);
    }
  };

  // Compute status badge
  const getStatusInfo = () => {
    if (isListening) {
      return {
        text: activeMode === 'assistant' ? 'Listening...' : 'Dictating...',
        color: 'bg-rose-500 shadow-rose-500/50 animate-pulse',
      };
    }
    if (isBusy) {
      return {
        text: 'Thinking...',
        color: 'bg-amber-400 shadow-amber-400/50 animate-ping',
      };
    }
    if (voiceError) {
      return {
        text: 'Error',
        color: 'bg-rose-600 shadow-rose-600/50',
      };
    }
    return {
      text: mood === 'happy' ? 'Happy' : mood === 'thinking' ? 'Thinking' : 'Ready',
      color: 'bg-emerald-400 shadow-emerald-400/50',
    };
  };

  const statusInfo = getStatusInfo();

  // Speech bubble text
  const currentBubbleText =
    voiceError ||
    assistantFeedback ||
    (isListening ? lastTranscript || (activeMode === 'assistant' ? 'Listening for request...' : 'Dictating...') : null) ||
    (!bubbleDismissed ? 'Tap me to talk or drag me anywhere!' : null);

  return (
    <div
      className="w-[260px] h-[320px] select-none rounded-3xl p-3 flex flex-col justify-between overflow-hidden relative border border-[#2d2f4d]/80 bg-[#0d0e18]/92 backdrop-blur-xl shadow-[0_16px_40px_rgba(0,0,0,0.7)] text-gray-100"
      style={{ WebkitAppRegion: 'drag' } as React.CSSProperties}
    >
      {/* Top Header / Drag Bar */}
      <div
        data-tauri-drag-region
        className="flex items-center justify-between px-1.5 py-1 cursor-move"
      >
        {/* Status Indicator */}
        <div className="flex items-center gap-2">
          <div className={`w-2 h-2 rounded-full ${statusInfo.color} shadow-sm`} />
          <span className="text-[11px] font-semibold text-gray-300 tracking-wide flex items-center gap-1">
            Dex <span className="text-[10px] text-gray-400 font-normal">({statusInfo.text})</span>
          </span>
        </div>

        {/* Quick Top Window Controls */}
        <div
          data-tauri-drag-region="false"
          className="flex items-center gap-1"
          style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        >
          <button
            onClick={() => void handleOpenDashboard('chat')}
            title="Open Full Dashboard"
            className="w-6 h-6 rounded-lg bg-[#18192b] hover:bg-violet-600/30 text-gray-400 hover:text-violet-200 flex items-center justify-center transition-colors border border-[#2b2d45]"
          >
            <Maximize2 className="w-3 h-3" />
          </button>
          <button
            onClick={() => void handleOpenDashboard('settings')}
            title="Settings"
            className="w-6 h-6 rounded-lg bg-[#18192b] hover:bg-violet-600/30 text-gray-400 hover:text-violet-200 flex items-center justify-center transition-colors border border-[#2b2d45]"
          >
            <Settings className="w-3 h-3" />
          </button>
          <button
            onClick={() => void handleMinimize()}
            title="Minimize"
            className="w-6 h-6 rounded-lg bg-[#18192b] hover:bg-rose-500/20 text-gray-400 hover:text-rose-300 flex items-center justify-center transition-colors border border-[#2b2d45]"
          >
            <Minus className="w-3 h-3" />
          </button>
        </div>
      </div>

      {/* Speech Bubble / Dynamic Feedback */}
      <div
        data-tauri-drag-region="false"
        style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        className="min-h-[44px] flex items-center justify-center px-1"
      >
        {currentBubbleText && (
          <div className="relative group w-full bg-[#17182a]/95 border border-[#303352] rounded-2xl px-3 py-1.5 shadow-lg text-[11px] leading-snug text-gray-200 text-center animate-fade-in">
            <span className="line-clamp-2">{currentBubbleText}</span>
            <button
              onClick={() => setBubbleDismissed(true)}
              className="absolute -top-1.5 -right-1.5 w-4 h-4 rounded-full bg-[#24263f] hover:bg-rose-500 text-gray-400 hover:text-white items-center justify-center hidden group-hover:flex transition-colors text-[9px]"
              title="Dismiss"
            >
              ×
            </button>
          </div>
        )}
      </div>

      {/* Mascot Center Zone */}
      <div
        data-tauri-drag-region="false"
        style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        className="relative flex items-center justify-center my-0.5 cursor-pointer"
        onClick={() => void handlePetClick()}
        title="Tap Dex to talk!"
      >
        {/* Animated listening ring */}
        {isListening && (
          <div
            className="absolute rounded-full border-2 border-rose-500/40 animate-ping pointer-events-none"
            style={{
              width: `${110 + audioLevel * 60}px`,
              height: `${110 + audioLevel * 60}px`,
            }}
          />
        )}
        <div className="relative transform transition-transform hover:scale-105 active:scale-95">
          <PetCanvas size={120} interactive={false} />
        </div>
      </div>

      {/* Bottom Floating Control Bar */}
      <div
        data-tauri-drag-region="false"
        style={{ WebkitAppRegion: 'no-drag' } as React.CSSProperties}
        className="flex flex-col gap-2 pt-1"
      >
        {/* Mode Selector Switch (Assistant vs Dictate) */}
        <div className="grid grid-cols-2 gap-1 p-0.5 rounded-xl bg-[#141525] border border-[#26283d] text-[10px]">
          <button
            onClick={() => setActiveMode('assistant')}
            className={`flex items-center justify-center gap-1 py-1 rounded-lg transition-all font-medium ${
              activeMode === 'assistant'
                ? 'bg-violet-600 text-white shadow-sm'
                : 'text-gray-400 hover:text-gray-200'
            }`}
          >
            <Bot className="w-3 h-3" />
            <span>Assistant</span>
          </button>
          <button
            onClick={() => setActiveMode('dictation')}
            className={`flex items-center justify-center gap-1 py-1 rounded-lg transition-all font-medium ${
              activeMode === 'dictation'
                ? 'bg-violet-600 text-white shadow-sm'
                : 'text-gray-400 hover:text-gray-200'
            }`}
          >
            <FileText className="w-3 h-3" />
            <span>Dictate</span>
          </button>
        </div>

        {/* Action Controls */}
        <div className="flex items-center justify-center gap-3">
          {/* Main Tap-to-Talk Mic Button */}
          <button
            onClick={() => void handleMicToggle()}
            className={`relative flex items-center justify-center gap-2 px-6 py-2 rounded-2xl font-semibold text-xs transition-all shadow-lg cursor-pointer ${
              isListening
                ? 'bg-rose-600 hover:bg-rose-500 text-white shadow-rose-600/30 animate-pulse'
                : isBusy
                ? 'bg-amber-600 text-white cursor-wait'
                : 'bg-gradient-to-r from-violet-600 to-indigo-600 hover:from-violet-500 hover:to-indigo-500 text-white shadow-violet-600/30 hover:scale-[1.02] active:scale-[0.98]'
            }`}
          >
            {isListening ? (
              <>
                <MicOff className="w-4 h-4" />
                <span>Stop</span>
              </>
            ) : isBusy ? (
              <>
                <Sparkles className="w-4 h-4 animate-spin" />
                <span>Thinking</span>
              </>
            ) : (
              <>
                <Mic className="w-4 h-4" />
                <span>Tap to Talk</span>
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
};
