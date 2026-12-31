// Non-Focus-Stealing Floating Voice & Dictation HUD
// Clearly distinguishes Voice Assistant (F9) from Smart Dictation (F8).

import React, { useEffect, useState } from 'react';
import {
  AlertCircle,
  Bot,
  CheckCircle2,
  Mic,
  MicOff,
  ShieldAlert,
  Sparkles,
  Volume2,
  X,
} from 'lucide-react';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';
import { ttsService } from '../../services/ttsService';

export const DictationHUD: React.FC = () => {
  const {
    state,
    mode,
    sessionType,
    audioLevel,
    lastTranscript,
    assistantFeedback,
    actionStatus,
    error,
    stopDictation,
    cancelDictation,
    reset,
  } = useVoiceStore();

  const execStatus = useExecutionStore((s) => s.status);
  const [isSpeaking, setIsSpeaking] = useState(false);

  useEffect(() => {
    return ttsService.onSpeakingChange((speaking) => setIsSpeaking(speaking));
  }, []);

  useEffect(() => {
    if (state !== 'cancelled' && state !== 'error') return;
    const t = window.setTimeout(() => reset(), state === 'cancelled' ? 1600 : 4000);
    return () => window.clearTimeout(t);
  }, [state, reset]);

  if (state === 'idle') {
    return null;
  }

  const isListening = state === 'listening';
  const isTranscribing = state === 'transcribing';
  const isRouting = state === 'routing';
  const isCancelled = state === 'cancelled';
  const isError = state === 'error';
  const isAssistant = sessionType === 'assistant';

  const getAssistantLabel = () => {
    if (isError) return 'Voice Assistant Error';
    if (isCancelled) return 'Voice Cancelled';
    if (execStatus === 'waiting_approval') return 'Awaiting Approval';
    if (isListening) return 'Voice Assistant · Listening';
    if (isRouting || execStatus === 'planning') return 'Voice Assistant · Thinking';
    if (execStatus === 'executing' || execStatus === 'observing') return 'Voice Assistant · Acting';
    if (isSpeaking) return 'Voice Assistant · Speaking';
    return 'Voice Assistant · Processing';
  };

  const getDictationLabel = () => {
    if (isError) return 'Dictation Failed';
    if (isCancelled) return 'Dictation Cancelled';
    if (isListening) return mode === 'toggle' ? 'Smart Dictation · Recording' : 'Dictation · Push-to-Talk';
    if (isTranscribing) return 'Smart Dictation · Transcribing';
    if (isRouting) return 'Smart Dictation · Cleaning';
    return 'Smart Dictation · Ready';
  };

  return (
    <div
      role="status"
      aria-live="polite"
      className="fixed bottom-4 right-5 z-40 pointer-events-none"
    >
      <div
        className={`pointer-events-auto flex items-center gap-3.5 px-4 py-2.5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border shadow-[var(--shadow-lg)] text-[var(--text-primary)] min-w-[300px] max-w-[520px] ${
          isError
            ? 'border-[var(--error-border)]'
            : isAssistant
              ? 'border-[var(--accent-border)]'
              : 'border-[var(--info-border)]'
        }`}
      >
        {/* Mode & State Indicator */}
        <div
          className={`w-9 h-9 rounded-[var(--radius-md)] flex items-center justify-center shrink-0 ${
            isError
              ? 'bg-[var(--error-soft)] text-[var(--error)]'
              : isAssistant
                ? execStatus === 'waiting_approval'
                  ? 'bg-[var(--warning-soft)] text-[var(--warning)]'
                  : 'bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'bg-[var(--info-soft)] text-[var(--info)]'
          }`}
        >
          {isError ? (
            <AlertCircle className="w-4 h-4" />
          ) : isCancelled ? (
            <MicOff className="w-4 h-4" />
          ) : isAssistant ? (
            execStatus === 'waiting_approval' ? (
              <ShieldAlert className="w-4 h-4" />
            ) : isSpeaking ? (
              <Volume2 className="w-4 h-4" />
            ) : isRouting ? (
              <Sparkles className="w-4 h-4 animate-pulse" />
            ) : (
              <Bot className="w-4 h-4" />
            )
          ) : isListening ? (
            <Mic className="w-4 h-4" />
          ) : isTranscribing || isRouting ? (
            <Sparkles className="w-4 h-4 animate-pulse" />
          ) : (
            <CheckCircle2 className="w-4 h-4" />
          )}
        </div>

        {/* Status Text & Real Audio Level */}
        <div className="flex-1 min-w-0">
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-semibold tracking-tight text-[var(--text-primary)] truncate">
              {isAssistant ? getAssistantLabel() : getDictationLabel()}
            </span>
            {isListening && (
              <span className="text-[11px] font-mono text-[var(--text-muted)] shrink-0">
                {Math.round(audioLevel * 100)}%
              </span>
            )}
          </div>

          {isListening && (
            <div className="w-full bg-[var(--bg-elevated)] rounded-full h-1.5 mt-1.5 overflow-hidden">
              <div
                className={`h-full transition-all duration-75 ${
                  isAssistant ? 'bg-[var(--accent)]' : 'bg-[var(--info)]'
                }`}
                style={{ width: `${Math.max(4, Math.min(100, audioLevel * 100))}%` }}
              />
            </div>
          )}

          {actionStatus && !error && (
            <p className="text-xs text-[var(--text-secondary)] truncate mt-1">{actionStatus}</p>
          )}
          {!actionStatus && assistantFeedback && (
            <p className="text-xs text-[var(--accent)] font-medium truncate mt-1">
              {assistantFeedback}
            </p>
          )}
          {!assistantFeedback && !actionStatus && lastTranscript && (isListening || isTranscribing || isRouting) && (
            <p className="text-xs text-[var(--text-secondary)] truncate mt-1 italic">
              "{lastTranscript}"
            </p>
          )}
          {error && <p className="text-xs text-[var(--error)] truncate mt-0.5">{error}</p>}
        </div>

        {/* Actions */}
        <div className="flex items-center gap-1.5 pl-2 border-l border-[var(--border-subtle)] shrink-0">
          {isListening && mode === 'toggle' && (
            <button
              type="button"
              onClick={() => void stopDictation()}
              className="px-2.5 py-1 text-xs font-medium rounded-[var(--radius-sm)] bg-[var(--accent-soft)] text-[var(--accent)] hover:opacity-90 border border-[var(--accent-border)] cursor-pointer"
            >
              Done
            </button>
          )}
          <button
            type="button"
            onClick={() => void cancelDictation()}
            aria-label="Cancel voice session"
            title="Cancel (Esc)"
            className="p-1.5 rounded-[var(--radius-sm)] text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </div>
    </div>
  );
};
