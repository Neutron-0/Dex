// Approval Modal for Security & Human-in-the-loop Gates
// Uses native <dialog> via our Dialog primitive, preserving all ApprovalService semantics.

import React, { useEffect, useMemo, useState } from 'react';
import { Check, ChevronDown, ChevronRight, ShieldAlert, Terminal, X } from 'lucide-react';
import { useChatStore } from '../../stores/chatStore';
import { useExecutionStore } from '../../stores/executionStore';
import { Button, Dialog } from '../../components/ui';

function summarizeArgs(argsJson: string): { target?: string; entries: Array<[string, string]> } {
  if (!argsJson) return { entries: [] };
  try {
    const parsed = JSON.parse(argsJson) as Record<string, unknown>;
    if (!parsed || typeof parsed !== 'object') return { entries: [] };
    const entries = Object.entries(parsed).map(([k, v]) => [
      k,
      typeof v === 'string' ? v : JSON.stringify(v),
    ]) as Array<[string, string]>;
    const targetKey = ['path', 'file_path', 'url', 'command', 'app_name', 'target', 'hwnd'].find(
      (k) => k in parsed
    );
    return {
      target: targetKey ? String(parsed[targetKey]) : undefined,
      entries,
    };
  } catch {
    return { entries: [] };
  }
}

export const ApprovalModal: React.FC = () => {
  const { approvalDialog, setApprovalDialog } = useChatStore();
  const { approveStep } = useExecutionStore();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showRaw, setShowRaw] = useState(false);

  const isOpen = Boolean(approvalDialog && approvalDialog.isOpen);
  const parsedArgs = useMemo(
    () => summarizeArgs(approvalDialog?.argsJson ?? ''),
    [approvalDialog?.argsJson]
  );

  useEffect(() => {
    setError(null);
    setShowRaw(false);
  }, [approvalDialog?.executionId, approvalDialog?.stepId]);

  const handleResolve = async (approved: boolean) => {
    if (pending || !approvalDialog) return;
    setPending(true);
    setError(null);
    const captured = approvalDialog;
    try {
      await approveStep(captured.executionId, captured.stepId, approved);
      const current = useChatStore.getState().approvalDialog;
      if (
        current &&
        current.executionId === captured.executionId &&
        current.stepId === captured.stepId
      ) {
        setApprovalDialog(null);
      }
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setPending(false);
    }
  };

  return (
    <Dialog
      open={isOpen}
      onClose={() => {
        if (!pending && approvalDialog) {
          void handleResolve(false);
        }
      }}
      titleId="approval-title"
      className="w-full max-w-lg"
    >
      {approvalDialog ? (
        <div className="space-y-4">
        <div className="flex items-start gap-3">
          <div className="p-2.5 rounded-[var(--radius-md)] bg-[var(--warning-soft)] border border-[var(--warning-border)] text-[var(--warning)] shrink-0">
            <ShieldAlert className="w-5 h-5" />
          </div>
          <div className="min-w-0">
            <h1 id="approval-title" className="text-base font-semibold text-[var(--text-primary)]">
              Permission Required
            </h1>
            <p className="text-[13px] text-[var(--text-secondary)] mt-0.5">
              Dex is asking for your approval before performing this action.
            </p>
          </div>
        </div>

        <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-2.5 text-[13px]">
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-medium text-[var(--text-muted)]">Action</span>
            <span className="inline-flex items-center gap-1.5 text-xs font-mono px-2 py-0.5 rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--accent)]">
              <Terminal className="w-3 h-3" />
              {approvalDialog.toolName}
            </span>
          </div>

          <div>
            <div className="text-xs font-medium text-[var(--text-muted)] mb-0.5">What Dex wants to do</div>
            <p className="text-[var(--text-primary)] leading-relaxed">{approvalDialog.description}</p>
          </div>

          {parsedArgs.target && (
            <div>
              <div className="text-xs font-medium text-[var(--text-muted)] mb-0.5">Affected resource</div>
              <div className="text-xs font-mono text-[var(--text-primary)] bg-[var(--bg-surface)] px-2.5 py-1.5 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] break-all">
                {parsedArgs.target}
              </div>
            </div>
          )}

          <div className="text-xs text-[var(--text-secondary)] pt-1 border-t border-[var(--border-subtle)]">
            If approved, Dex will execute this step immediately. Rejecting cancels this action without making changes.
          </div>

          {approvalDialog.argsJson && (
            <div>
              <button
                type="button"
                onClick={() => setShowRaw((v) => !v)}
                className="inline-flex items-center gap-1 text-xs text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                {showRaw ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
                <span>Technical parameters</span>
              </button>
              {showRaw && (
                <pre className="mt-2 p-2.5 bg-[var(--bg-app)] border border-[var(--border-subtle)] rounded-[var(--radius-sm)] text-[11px] text-[var(--text-secondary)] font-mono max-h-36 overflow-y-auto whitespace-pre-wrap break-all">
                  {approvalDialog.argsJson}
                </pre>
              )}
            </div>
          )}
        </div>

        {error && (
          <p className="text-xs text-[var(--error)] bg-[var(--error-soft)] border border-[var(--error-border)] rounded-[var(--radius-sm)] px-3 py-2">
            {error}
          </p>
        )}

        <div className="flex items-center justify-end gap-2 pt-1">
          <Button
            autoFocus
            variant="secondary"
            onClick={() => void handleResolve(false)}
            disabled={pending}
            leftIcon={<X className="w-4 h-4" />}
          >
            Reject
          </Button>
          <Button
            variant="primary"
            onClick={() => void handleResolve(true)}
            loading={pending}
            leftIcon={<Check className="w-4 h-4" />}
          >
            {pending ? 'Resolving…' : 'Approve action'}
          </Button>
        </div>
      </div>
      ) : null}
    </Dialog>
  );
};
