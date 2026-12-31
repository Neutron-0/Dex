// Assistant Message Composer
// Multiline, auto-expanding, IME-safe Enter-to-send, clear focus state,
// and distinct Voice Assistant (F9) vs Smart Dictation (F8) triggers.

import React, { useEffect, useRef } from 'react';
import { ArrowUp, AudioLines, Eye, Mic, MicOff } from 'lucide-react';

interface MessageComposerProps {
  value: string;
  onChange: (value: string) => void;
  onSubmit: () => void;
  isExecuting: boolean;
  isAssistantListening: boolean;
  isDictationListening: boolean;
  onToggleAssistantVoice: () => void;
  onToggleDictation: () => void;
  dryRun: boolean;
  onToggleDryRun: () => void;
  placeholder?: string;
  autoFocus?: boolean;
}

export const MessageComposer: React.FC<MessageComposerProps> = ({
  value,
  onChange,
  onSubmit,
  isExecuting,
  isAssistantListening,
  isDictationListening,
  onToggleAssistantVoice,
  onToggleDictation,
  dryRun,
  onToggleDryRun,
  placeholder,
  autoFocus = false,
}) => {
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  }, [value]);

  const effectivePlaceholder =
    placeholder ??
    (isExecuting
      ? 'Dex is working on your request…'
      : isAssistantListening
        ? 'Voice Assistant listening — speak to Dex…'
        : isDictationListening
          ? 'Dictation active (F8)…'
          : 'Message Dex… (Enter to send, Shift+Enter for newline)');

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        onSubmit();
      }}
      className="w-full rounded-[4px] bg-[var(--bg-input)] border border-[var(--border-strong)] focus-within:border-[var(--accent)] transition-colors duration-[var(--duration-fast)]"
    >
      <label htmlFor="dex-composer-input" className="sr-only">
        Message Dex
      </label>
      <textarea
        ref={textareaRef}
        id="dex-composer-input"
        rows={1}
        maxLength={8000}
        autoFocus={autoFocus}
        value={value}
        disabled={isExecuting}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault();
            if (e.nativeEvent.isComposing || e.keyCode === 229) return;
            onSubmit();
          }
        }}
        placeholder={effectivePlaceholder}
        className="w-full resize-none bg-transparent px-3 pt-2.5 pb-1.5 text-[14px] leading-snug text-[var(--text-primary)] placeholder:text-[var(--text-muted)] outline-none focus-visible:shadow-none disabled:opacity-50 max-h-[160px]"
      />

      <div className="flex items-center justify-between px-3 pb-2.5 pt-1 gap-2">
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onToggleAssistantVoice}
            aria-pressed={isAssistantListening}
            aria-label={isAssistantListening ? 'Stop Voice Assistant' : 'Start Voice Assistant (F9)'}
            title={isAssistantListening ? 'Stop Voice Assistant' : 'Voice Assistant — talk to Dex (F9)'}
            className={`inline-flex items-center gap-1.5 h-8 px-2.5 rounded-[var(--radius-md)] text-xs font-medium transition-colors cursor-pointer ${
              isAssistantListening
                ? 'bg-[var(--accent)] text-[var(--accent-fg)]'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]'
            }`}
          >
            <AudioLines className="w-3.5 h-3.5" />
            <span className="hidden sm:inline">
              {isAssistantListening ? 'Listening…' : 'Voice'}
            </span>
          </button>

          <button
            type="button"
            onClick={onToggleDictation}
            aria-pressed={isDictationListening}
            aria-label={isDictationListening ? 'Stop Smart Dictation' : 'Start Smart Dictation (F8)'}
            title={isDictationListening ? 'Stop Smart Dictation' : 'Smart Dictation — type with your voice (F8)'}
            className={`inline-flex items-center gap-1.5 h-8 px-2.5 rounded-[var(--radius-md)] text-xs font-medium transition-colors cursor-pointer ${
              isDictationListening
                ? 'bg-[var(--info-soft)] text-[var(--info)] border border-[var(--info-border)]'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]'
            }`}
          >
            {isDictationListening ? (
              <MicOff className="w-3.5 h-3.5" />
            ) : (
              <Mic className="w-3.5 h-3.5" />
            )}
            <span className="hidden sm:inline">Dictate</span>
          </button>

          <button
            type="button"
            onClick={onToggleDryRun}
            aria-pressed={dryRun}
            title="Preview plan without executing actions"
            aria-label="Toggle dry run preview"
            className={`inline-flex items-center gap-1.5 h-8 px-2.5 rounded-[var(--radius-md)] text-xs font-medium transition-colors cursor-pointer ${
              dryRun
                ? 'bg-[var(--warning-soft)] text-[var(--warning)] border border-[var(--warning-border)]'
                : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'
            }`}
          >
            <Eye className="w-3.5 h-3.5" />
            <span className="hidden sm:inline">Preview</span>
          </button>
        </div>

        <button
          type="submit"
          disabled={!value.trim() || isExecuting}
          aria-label="Send message"
          title="Send message (Enter)"
          className={`w-7 h-7 rounded-[4px] flex items-center justify-center transition-colors duration-[var(--duration-fast)] shrink-0 ${
            !value.trim() || isExecuting
              ? 'bg-[var(--bg-elevated)] text-[var(--text-muted)] cursor-not-allowed'
              : 'bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[var(--accent-fg)] cursor-pointer'
          }`}
        >
          <ArrowUp className="w-4 h-4" />
        </button>
      </div>
    </form>
  );
};
