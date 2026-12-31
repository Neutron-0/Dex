// Step Card inside Chat Messages

import React, { useState } from 'react';
import { CheckCircle2, AlertCircle, Loader2, ChevronDown, ChevronRight, Terminal } from 'lucide-react';

interface StepCardProps {
  stepNumber: number;
  intent: string;
  toolName?: string | null;
  status: string;
  observation?: string | null;
}

export const StepCard: React.FC<StepCardProps> = ({
  stepNumber,
  intent,
  toolName,
  status,
  observation,
}) => {
  const [expanded, setExpanded] = useState(false);

  return (
    <div className="rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] overflow-hidden my-1.5 transition-all text-xs">
      <button
        type="button"
        aria-expanded={expanded}
        onClick={() => setExpanded(!expanded)}
        className="flex w-full items-center justify-between p-2.5 cursor-pointer hover:bg-[var(--bg-elevated)] transition-colors text-left"
      >
        <div className="flex items-center gap-2 overflow-hidden">
          {status === 'executing' ? (
            <Loader2 className="w-3.5 h-3.5 animate-spin text-[var(--accent)] shrink-0" />
          ) : status === 'success' ? (
            <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
          ) : status === 'failed' ? (
            <AlertCircle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
          ) : (
            <div className="w-3.5 h-3.5 rounded-full border border-gray-600 shrink-0" />
          )}

          <span className="font-mono text-gray-400 text-[11px] shrink-0">#{stepNumber}</span>
          <span className="font-medium text-gray-200 truncate">{intent}</span>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {toolName && (
            <span className="flex items-center gap-1 text-[10px] text-[var(--accent)] bg-[var(--accent-soft)] px-2 py-0.5 rounded-md border border-[var(--accent-border)]">
              <Terminal className="w-2.5 h-2.5" />
              {toolName}
            </span>
          )}
          {expanded ? <ChevronDown className="w-3.5 h-3.5 text-gray-400" /> : <ChevronRight className="w-3.5 h-3.5 text-gray-400" />}
        </div>
      </button>

      {expanded && observation && (
        <div className="p-3 bg-[var(--bg-app)] border-t border-[var(--border-subtle)] font-mono text-[11px] text-emerald-300/90 whitespace-pre-wrap break-all max-h-48 overflow-y-auto">
          {observation}
        </div>
      )}
    </div>
  );
};
