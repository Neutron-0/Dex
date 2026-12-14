// Approval Modal for Security & Human-in-the-loop Gates

import React from 'react';
import { useChatStore } from '../../stores/chatStore';
import { useExecutionStore } from '../../stores/executionStore';
import { ShieldAlert, Check, X, Terminal } from 'lucide-react';

export const ApprovalModal: React.FC = () => {
  const { approvalDialog, setApprovalDialog } = useChatStore();
  const { approveStep } = useExecutionStore();
  const [pending, setPending] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);

  if (!approvalDialog || !approvalDialog.isOpen) return null;

  const handleResolve = async (approved: boolean) => {
    if (pending) return;
    setPending(true);
    setError(null);
    const captured = approvalDialog;
    try {
      // The execution id is carried by the dialog: the decision must reach
      // the run that asked for it, not whichever run happens to be current.
      await approveStep(captured.executionId, captured.stepId, approved);
      // Close only if this dialog is still the open one: a newer request may
      // have replaced it while the invoke was in flight, and nulling it
      // would strand that execution with no visible decision path.
      const current = useChatStore.getState().approvalDialog;
      if (
        current &&
        current.executionId === captured.executionId &&
        current.stepId === captured.stepId
      ) {
        setApprovalDialog(null);
      }
    } catch (e: unknown) {
      // Keep the dialog open on failure so the user can retry — closing it
      // would strand the execution in WaitingApproval with no visible path.
      setError(String(e));
    } finally {
      setPending(false);
    }
  };

  return (
    <div className="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4 z-50 animate-in fade-in duration-150">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="approval-title"
        className="w-full max-w-md bg-[#13141f] border border-amber-500/40 rounded-2xl p-5 shadow-2xl space-y-4"
      >
        <div className="flex items-center gap-3">
          <div className="p-2.5 rounded-xl bg-amber-950/60 border border-amber-500/30 text-amber-400">
            <ShieldAlert className="w-6 h-6" />
          </div>
          <div>
            <h3 id="approval-title" className="text-sm font-semibold text-gray-100">Permission Approval Required</h3>
            <p className="text-xs text-gray-400">Dex is requesting authorization to execute an action.</p>
          </div>
        </div>

        <div className="p-3.5 bg-[#1a1b2b] rounded-xl border border-[#2b2d44] space-y-2 text-xs">
          <div className="flex items-center gap-2 text-violet-300 font-mono font-medium">
            <Terminal className="w-3.5 h-3.5" />
            <span>{approvalDialog.toolName}</span>
          </div>
          <p className="text-gray-300">{approvalDialog.description}</p>
          {approvalDialog.argsJson && (
            <pre className="p-2 bg-[#0e0f18] rounded-lg text-[11px] text-gray-300 font-mono max-h-32 overflow-y-auto">
              {approvalDialog.argsJson}
            </pre>
          )}
        </div>

        {error && <p className="text-xs text-rose-300">{error}</p>}

        <div className="flex items-center justify-end gap-2 pt-2">
          <button
            autoFocus
            onClick={() => handleResolve(false)}
            disabled={pending}
            className="flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-medium text-gray-300 bg-[#202234] hover:bg-[#2b2e45] transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
          >
            <X className="w-3.5 h-3.5" />
            Reject
          </button>
          <button
            onClick={() => handleResolve(true)}
            disabled={pending}
            className="flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-medium text-white bg-amber-600 hover:bg-amber-500 transition-colors shadow-lg shadow-amber-600/30 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            <Check className="w-3.5 h-3.5" />
            {pending ? 'Resolving…' : 'Authorize Action'}
          </button>
        </div>
      </div>
    </div>
  );
};
