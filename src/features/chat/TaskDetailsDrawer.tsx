// Conversational Task Details Drawer
// Translates execution steps into plain-language progress and lets the user
// inspect completed, pending, and failed actions without needing a node graph.

import React, { useState } from 'react';
import {
  AlertCircle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Loader2,
  Pause,
  ShieldAlert,
  XCircle,
} from 'lucide-react';
import type { ChatStepSummary } from '../../stores/chatStore';

interface TaskDetailsDrawerProps {
  status?: 'running' | 'completed' | 'failed' | 'waiting_approval' | 'cancelled' | 'paused';
  steps: ChatStepSummary[];
}

export function getExecutionProgressText(
  status?: TaskDetailsDrawerProps['status'],
  steps?: ChatStepSummary[]
): string {
  if (status === 'waiting_approval') return 'Waiting for your approval…';
  if (status === 'paused') return 'Task paused';
  if (status === 'cancelled') return 'Task cancelled';
  if (status === 'failed') return 'Task stopped with an error';
  if (status === 'completed') {
    const count = steps?.length ?? 0;
    return count > 0 ? `Completed ${count} action${count === 1 ? '' : 's'}` : 'Task completed';
  }
  const active = steps?.find((s) => s.status === 'executing' || s.status === 'running');
  if (active) return `${active.intent}…`;
  if (steps && steps.length > 0) return 'Finishing the task…';
  return 'Understanding your request…';
}

export const TaskDetailsDrawer: React.FC<TaskDetailsDrawerProps> = ({ status, steps }) => {
  const [expanded, setExpanded] = useState(false);

  if (steps.length === 0 && status !== 'running' && status !== 'waiting_approval' && status !== 'paused') {
    return null;
  }

  const label = getExecutionProgressText(status, steps);
  const isBusy = status === 'running';

  return (
    <div className="my-1.5 rounded-[4px] border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
      <button
        type="button"
        onClick={() => setExpanded((v) => !v)}
        aria-expanded={expanded}
        className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 text-left text-[12px] hover:bg-[var(--bg-hover)] transition-colors duration-[var(--duration-fast)] cursor-pointer"
      >
        <span className="flex items-center gap-2 min-w-0">
          {isBusy ? (
            <Loader2 className="w-3.5 h-3.5 text-[var(--accent)] animate-spin shrink-0" />
          ) : status === 'waiting_approval' ? (
            <ShieldAlert className="w-3.5 h-3.5 text-[var(--warning)] shrink-0" />
          ) : status === 'paused' ? (
            <Pause className="w-3.5 h-3.5 text-[var(--warning)] shrink-0" />
          ) : status === 'failed' ? (
            <AlertCircle className="w-3.5 h-3.5 text-[var(--error)] shrink-0" />
          ) : status === 'cancelled' ? (
            <XCircle className="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0" />
          ) : (
            <CheckCircle2 className="w-3.5 h-3.5 text-[var(--success)] shrink-0" />
          )}
          <span className="font-medium text-[var(--text-secondary)] truncate">{label}</span>
        </span>
        {steps.length > 0 && (
          <span className="flex items-center gap-1 text-[11px] text-[var(--text-muted)] shrink-0">
            <span>{expanded ? 'Hide details' : 'Details'}</span>
            {expanded ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
          </span>
        )}
      </button>

      {expanded && steps.length > 0 && (
        <div className="border-t border-[var(--border-subtle)] px-3 py-2 space-y-2 bg-[var(--bg-app)]/40">
          {steps.map((s) => (
            <div key={s.stepNumber} className="flex items-start gap-2.5 text-xs">
              <span className="mt-0.5 shrink-0">
                {s.status === 'success' ? (
                  <CheckCircle2 className="w-3.5 h-3.5 text-[var(--success)]" />
                ) : s.status === 'failed' ? (
                  <AlertCircle className="w-3.5 h-3.5 text-[var(--error)]" />
                ) : s.status === 'executing' || s.status === 'running' ? (
                  <Loader2 className="w-3.5 h-3.5 text-[var(--accent)] animate-spin" />
                ) : (
                  <Clock className="w-3.5 h-3.5 text-[var(--text-muted)]" />
                )}
              </span>
              <div className="flex-1 min-w-0">
                <div className="text-[var(--text-primary)] font-medium leading-snug">
                  {s.intent}
                </div>
                {s.observation && (
                  <div className="text-[11px] text-[var(--text-muted)] mt-0.5 break-words">
                    {s.observation}
                  </div>
                )}
              </div>
              {s.toolName && (
                <span className="text-[12px] font-mono px-1.5 py-0.5 rounded-[4px] bg-[var(--bg-elevated)] text-[var(--text-muted)] shrink-0">
                  {s.toolName}
                </span>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
