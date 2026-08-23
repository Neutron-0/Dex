import React from 'react';
import { useVoiceStore } from '../../stores/voiceStore';
import { Mic, MicOff, X, Sparkles, AlertCircle } from 'lucide-react';

export const DictationHUD: React.FC = () => {
  const { state, mode, audioLevel, lastTranscript, error, stopDictation, cancelDictation } = useVoiceStore();

  if (state === 'idle') {
    return null;
  }

  const isListening = state === 'listening';
  const isTranscribing = state === 'transcribing';
  const isCancelled = state === 'cancelled';
  const isError = state === 'error';

  return (
    <div className="fixed bottom-8 left-1/2 -translate-x-1/2 z-50 animate-in fade-in slide-in-from-bottom-4 duration-200">
      <div className="flex items-center gap-3.5 px-4 py-2.5 rounded-2xl bg-neutral-900/90 border border-neutral-700/60 shadow-2xl backdrop-blur-xl text-neutral-100 min-w-[280px] max-w-[480px]">
        {/* State Icon Indicator */}
        <div className="relative flex items-center justify-center">
          {isListening && (
            <div
              className="absolute inset-0 rounded-full bg-cyan-500/20 animate-ping"
              style={{ transform: `scale(${1 + audioLevel * 1.5})` }}
            />
          )}
          <div
            className={`w-9 h-9 rounded-xl flex items-center justify-center transition-colors ${
              isListening
                ? 'bg-cyan-500/20 text-cyan-400 border border-cyan-500/40'
                : isTranscribing
                ? 'bg-amber-500/20 text-amber-400 border border-amber-500/40 animate-pulse'
                : isError
                ? 'bg-rose-500/20 text-rose-400 border border-rose-500/40'
                : 'bg-neutral-800 text-neutral-400 border border-neutral-700'
            }`}
          >
            {isListening ? (
              <Mic className="w-4 h-4" />
            ) : isTranscribing ? (
              <Sparkles className="w-4 h-4" />
            ) : isError ? (
              <AlertCircle className="w-4 h-4" />
            ) : (
              <MicOff className="w-4 h-4" />
            )}
          </div>
        </div>

        {/* Content / Waveform */}
        <div className="flex-1 min-w-0">
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-semibold tracking-wide uppercase text-neutral-300">
              {isListening
                ? mode === 'toggle'
                  ? 'Listening (Toggle)'
                  : 'Push-to-Talk'
                : isTranscribing
                ? 'Transcribing...'
                : isCancelled
                ? 'Cancelled'
                : isError
                ? 'Voice Error'
                : 'Voice Ready'}
            </span>
            {isListening && (
              <span className="text-[10px] text-cyan-400/80 font-mono">
                {Math.round(audioLevel * 100)}%
              </span>
            )}
          </div>

          {/* Volume Level Bar */}
          {isListening && (
            <div className="w-full bg-neutral-800 rounded-full h-1.5 mt-1.5 overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-cyan-500 to-teal-400 transition-all duration-75"
                style={{ width: `${Math.max(4, audioLevel * 100)}%` }}
              />
            </div>
          )}

          {/* Transcript / Error Preview */}
          {lastTranscript && isTranscribing && (
            <p className="text-xs text-neutral-300 truncate mt-1 italic">"{lastTranscript}"</p>
          )}
          {error && <p className="text-xs text-rose-400 truncate mt-0.5">{error}</p>}
        </div>

        {/* Actions */}
        <div className="flex items-center gap-1.5 pl-1 border-l border-neutral-800">
          {isListening && mode === 'toggle' && (
            <button
              onClick={() => void stopDictation()}
              className="px-2.5 py-1 text-xs font-medium rounded-lg bg-cyan-500/20 text-cyan-300 hover:bg-cyan-500/30 border border-cyan-500/30 transition-colors"
            >
              Done
            </button>
          )}
          <button
            onClick={() => void cancelDictation()}
            className="p-1 rounded-lg text-neutral-400 hover:text-neutral-200 hover:bg-neutral-800 transition-colors"
            title="Cancel dictation"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </div>
    </div>
  );
};
