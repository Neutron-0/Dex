// Signature Activity Line
// Hidden when idle so it adds zero noise.
// In Chat, approvals use the inline card only (suppressApproval=true).
// Every error includes a button that opens the screen that fixes it.

import React from 'react';
import { Square, X } from 'lucide-react';
import { Button, StatusDot, Tone } from './ui';
import { useExecutionStore } from '../stores/executionStore';
import { useVoiceStore } from '../stores/voiceStore';
import { safeInvoke } from '../services/tauriBridge';

export type ActivitySurface = 'header' | 'summon' | 'overlay';

export interface ErrorFixTarget {
  label: string;
  tab: 'settings';
  section: 'assistant' | 'voice' | 'privacy' | 'general';
}

export function resolveErrorFix(message: string): ErrorFixTarget {
  const m = message.toLowerCase();
  if (m.includes('llama') || m.includes('model') || m.includes('gguf') || m.includes('offline') || m.includes('8080')) {
    return { label: 'Open Model settings', tab: 'settings', section: 'assistant' };
  }
  if (m.includes('mic') || m.includes('audio') || m.includes('voice') || m.includes('parakeet') || m.includes('dictat')) {
    return { label: 'Open Voice settings', tab: 'settings', section: 'voice' };
  }
  if (m.includes('privacy') || m.includes('permission') || m.includes('consent')) {
    return { label: 'Open Privacy settings', tab: 'settings', section: 'privacy' };
  }
  return { label: 'Open Settings', tab: 'settings', section: 'general' };
}

interface ActivityLineProps {
  surface?: ActivitySurface;
  className?: string;
  suppressApproval?: boolean;
  onDismiss?: () => void;
  onOpenApproval?: () => void;
  onFixError?: (target: ErrorFixTarget) => void;
}

export const ActivityLine: React.FC<ActivityLineProps> = ({
  surface = 'header',
  className = '',
  suppressApproval = false,
  onDismiss,
  onOpenApproval,
  onFixError,
}) => {
  const execStatus = useExecutionStore((s) => s.status);
  const currentExecution = useExecutionStore((s) => s.currentExecution);
  const currentGoal = currentExecution?.goal;
  const waitingStep = currentExecution?.steps?.find((s) => s.status === 'waiting_approval');
  const currentStep = currentExecution?.steps?.slice(-1)[0];
  const execError = useExecutionStore((s) => s.error);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);
  const approveStep = useExecutionStore((s) => s.approveStep);

  const voiceState = useVoiceStore((s) => s.state);
  const voiceMode = useVoiceStore((s) => s.mode);
  const sessionType = useVoiceStore((s) => s.sessionType);
  const audioLevel = useVoiceStore((s) => s.audioLevel);
  const lastTranscript = useVoiceStore((s) => s.lastTranscript);
  const actionStatus = useVoiceStore((s) => s.actionStatus);
  const assistantFeedback = useVoiceStore((s) => s.assistantFeedback);
  const voiceError = useVoiceStore((s) => s.error);
  const stopDictation = useVoiceStore((s) => s.stopDictation);
  const cancelDictation = useVoiceStore((s) => s.cancelDictation);

  const isListening = voiceState === 'listening';
  const isVoiceBusy = voiceState === 'transcribing' || voiceState === 'routing';
  const isExecActive =
    execStatus === 'planning' ||
    execStatus === 'executing' ||
    execStatus === 'observing' ||
    execStatus === 'recovering' ||
    execStatus === 'verifying';
  const rawNeedsApproval = execStatus === 'waiting_approval' && Boolean(waitingStep && currentExecution);
  const needsApproval = rawNeedsApproval && !suppressApproval;
  const errorMessage = voiceError || execError;

  const hasActivity = Boolean(
    needsApproval || errorMessage || isListening || isVoiceBusy || isExecActive || assistantFeedback
  );

  if (!hasActivity) {
    return null;
  }

  let tone: Tone = 'neutral';
  let pulse = false;
  let label = 'Idle';
  let detail = '';

  if (needsApproval && waitingStep) {
    tone = 'warning';
    label = 'Needs approval';
    detail = waitingStep.tool_name
      ? `${waitingStep.tool_name}${waitingStep.intent ? ` — ${waitingStep.intent}` : ''}`
      : waitingStep.intent || 'Review action before continuing';
  } else if (errorMessage) {
    tone = 'error';
    label = 'Failed';
    detail = errorMessage;
  } else if (isListening) {
    tone = 'info';
    pulse = true;
    label =
      sessionType === 'assistant'
        ? 'Listening'
        : voiceMode === 'toggle'
          ? 'Dictating (toggle)'
          : 'Dictating';
    detail = lastTranscript || 'Speak now';
  } else if (isVoiceBusy) {
    tone = 'accent';
    pulse = true;
    label =
      sessionType === 'assistant'
        ? 'Thinking'
        : voiceState === 'transcribing'
          ? 'Transcribing'
          : 'Cleaning text';
    detail = actionStatus || lastTranscript || '';
  } else if (isExecActive) {
    tone = 'success';
    pulse = true;
    label = execStatus === 'planning' ? 'Planning' : 'Working';
    detail = currentStep?.tool_name
      ? `${currentStep.tool_name}`
      : actionStatus || currentGoal || 'Running step';
  } else if (assistantFeedback) {
    tone = 'neutral';
    label = 'Done';
    detail = assistantFeedback;
  }

  const showStop = isListening || isVoiceBusy || isExecActive;
  const fixTarget = errorMessage && !needsApproval ? resolveErrorFix(errorMessage) : null;

  const handleStop = () => {
    if (isListening || isVoiceBusy) {
      void (voiceMode === 'toggle' && isListening ? stopDictation() : cancelDictation());
    }
    if (isExecActive) {
      void cancelExecution();
      void safeInvoke('kill_switch_stop').catch(() => {});
    }
  };

  const surfaceClasses =
    surface === 'overlay'
      ? 'bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[8px] shadow-[var(--shadow-floating)] px-3 py-2'
      : surface === 'summon'
        ? 'bg-[var(--bg-elevated)] border-t border-b border-[var(--border-subtle)] px-3 py-2'
        : 'bg-[var(--bg-surface)] border-b border-[var(--border-subtle)] px-3 py-1.5';

  return (
    <div
      role="status"
      aria-live="polite"
      data-activity-surface={surface}
      className={`flex items-center gap-2 min-w-0 w-full min-h-[36px] text-[12px] text-[var(--text-primary)] ${surfaceClasses} ${className}`}
    >
      <StatusDot tone={tone} pulse={pulse} />
      <span className="font-semibold shrink-0">{label}</span>

      {detail && (
        <span className="text-[var(--text-muted)] truncate min-w-0 flex-1" title={detail}>
          {detail}
        </span>
      )}
      {!detail && <span className="flex-1" />}

      {isListening && (
        <div
          aria-label={`Audio level ${Math.round(audioLevel * 100)}%`}
          className="w-16 h-1.5 bg-[var(--bg-hover)] rounded-[2px] overflow-hidden shrink-0"
        >
          <div
            className="h-full bg-[var(--state-listening)] transition-[width] duration-[var(--duration-fast)]"
            style={{ width: `${Math.max(4, Math.min(100, audioLevel * 100))}%` }}
          />
        </div>
      )}

      {fixTarget && onFixError && (
        <Button size="sm" variant="secondary" onClick={() => onFixError(fixTarget)}>
          {fixTarget.label}
        </Button>
      )}

      {needsApproval && waitingStep && currentExecution && (
        <div className="flex items-center gap-1 shrink-0">
          {onOpenApproval && (
            <Button size="sm" variant="ghost" onClick={onOpenApproval}>
              Details
            </Button>
          )}
          <Button
            size="sm"
            variant="secondary"
            onClick={() => void approveStep(currentExecution.id, waitingStep.id, false)}
          >
            Deny
          </Button>
          <Button
            size="sm"
            variant="primary"
            onClick={() => void approveStep(currentExecution.id, waitingStep.id, true)}
          >
            Allow
          </Button>
        </div>
      )}

      {showStop && (
        <Button
          size="sm"
          variant="secondary"
          onClick={handleStop}
          leftIcon={<Square className="w-3 h-3" />}
          aria-label="Stop"
        >
          Stop
        </Button>
      )}

      {onDismiss && !needsApproval && (
        <button
          type="button"
          onClick={onDismiss}
          aria-label="Dismiss status"
          className="p-1 rounded-[4px] text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer shrink-0"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      )}
    </div>
  );
};
