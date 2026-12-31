// Node Detail & Execution Payload Inspector Drawer

import React, { useEffect, useRef, useState } from 'react';
import { useGraphStore } from '../../stores/graphStore';
import { useExecutionStore } from '../../stores/executionStore';
import { tauriService } from '../../services/tauri';
import { X, Clock, Terminal, CheckCircle2, AlertCircle, Zap, Image as ImageIcon, Loader2 } from 'lucide-react';
import { describePayload, extractImageDataUrl, formatPayloadPreview } from './payloadUtils';

export const InspectorDrawer: React.FC = () => {
  const { nodes, selectedNodeId, isInspectorOpen, setInspectorOpen } = useGraphStore();
  const executionId = useExecutionStore((s) => s.currentExecution?.id ?? null);
  const node = nodes.find((n) => n.id === selectedNodeId);

  const payloadRef = node?.data.payloadRef ?? null;
  const [payload, setPayload] = useState<unknown>(undefined);
  const [payloadState, setPayloadState] = useState<'idle' | 'loading' | 'loaded' | 'missing' | 'error'>('idle');
  const [payloadError, setPayloadError] = useState<string | null>(null);
  // Request identity: a response for a previously selected step must not
  // be rendered as the payload of the currently selected one.
  const requestSeq = useRef(0);

  // Reset the viewer when a different step (or execution) is inspected.
  useEffect(() => {
    requestSeq.current += 1;
    setPayload(undefined);
    setPayloadState('idle');
    setPayloadError(null);
  }, [payloadRef, executionId]);

  if (!isInspectorOpen || !node) return null;

  const data = node.data;

  const loadPayload = async () => {
    if (!payloadRef || !executionId) return;
    const seq = ++requestSeq.current;
    const requestedRef = payloadRef;
    const requestedExecution = executionId;
    setPayloadState('loading');
    setPayloadError(null);
    try {
      const value = await tauriService.getPayload(requestedExecution, requestedRef);
      // Superseded by a newer selection or a newer request: drop it.
      if (seq !== requestSeq.current) return;
      if (value == null) {
        // Payloads live in the live execution's memory; a run reloaded from
        // history after restart no longer has one.
        setPayloadState('missing');
        return;
      }
      setPayload(value);
      setPayloadState('loaded');
    } catch (e: unknown) {
      if (seq !== requestSeq.current) return;
      setPayloadError(String(e));
      setPayloadState('error');
    }
  };

  const imageUrl = payloadState === 'loaded' ? extractImageDataUrl(payload) : null;

  return (
    <div className="absolute top-4 right-4 bottom-4 w-96 bg-[var(--bg-elevated)] border border-[var(--border-subtle)] rounded-2xl shadow-2xl z-30 flex flex-col overflow-hidden animate-in slide-in-from-right duration-200">
      {/* Header */}
      <div className="p-4 border-b border-[var(--border-subtle)] flex items-center justify-between">
        <div className="flex items-center gap-2">
          <div className="p-1.5 rounded-lg bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent)]">
            <Zap className="w-4 h-4" />
          </div>
          <div>
            <h3 className="text-sm font-semibold text-gray-100">Step Inspector</h3>
            <p className="text-[11px] text-gray-400 font-mono">{node.id}</p>
          </div>
        </div>
        <button
          onClick={() => setInspectorOpen(false)}
          className="p-1.5 rounded-lg text-gray-400 hover:text-gray-200 hover:bg-[var(--bg-elevated)] transition-colors"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4 text-xs">
        {/* Status */}
        <div className="bg-[var(--bg-surface)] rounded-xl p-3 border border-[var(--border-subtle)]">
          <div className="flex items-center justify-between">
            <span className="text-gray-400">Status</span>
            <span className="capitalize font-medium text-[var(--accent)]">{data.status}</span>
          </div>
          {data.durationMs && (
            <div className="flex items-center justify-between mt-2 pt-2 border-t border-[var(--border-subtle)] text-gray-400">
              <span>Duration</span>
              <span className="font-mono text-gray-200">{data.durationMs}ms</span>
            </div>
          )}
        </div>

        {/* Intent */}
        <div>
          <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
            Goal / Intent
          </label>
          <div className="p-3 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-gray-200 leading-relaxed">
            {data.intent || data.label}
          </div>
        </div>

        {/* Thought Process */}
        {data.thought && (
          <div>
            <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
              Agent Thought
            </label>
            <div className="p-3 rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent)] leading-relaxed italic">
              "{data.thought}"
            </div>
          </div>
        )}

        {/* Tool Call */}
        {data.toolName && (
          <div>
            <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
              Tool Action
            </label>
            <div className="p-3 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] flex items-center gap-2">
              <Terminal className="w-4 h-4 text-[var(--accent)]" />
              <span className="font-mono font-medium text-[var(--accent)]">{data.toolName}</span>
            </div>
          </div>
        )}

        {/* Observation / Output */}
        {data.observationSummary && (
          <div>
            <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
              Observation / Result
            </label>
            <pre className="p-3 rounded-xl bg-[var(--bg-app)] border border-[var(--border-subtle)] text-emerald-300 font-mono text-[11px] whitespace-pre-wrap break-all max-h-60 overflow-y-auto leading-relaxed">
              {data.observationSummary}
            </pre>
          </div>
        )}

        {/* Stored payload (screenshots, DOM dumps, large tool output) */}
        {data.payloadRef && (
          <div>
            <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
              Stored Payload
            </label>
            <div className="p-3 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono text-[11px] text-gray-300 truncate">{data.payloadRef}</span>
                {payloadState === 'idle' && (
                  <button
                    onClick={() => void loadPayload()}
                    disabled={!executionId}
                    className="px-2 py-1 rounded-lg bg-[var(--bg-hover)] hover:bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[11px] text-gray-200 disabled:opacity-50 shrink-0"
                    title={executionId ? 'Fetch the stored payload for this step' : 'No execution loaded'}
                  >
                    Load
                  </button>
                )}
                {payloadState === 'loading' && <Loader2 className="w-4 h-4 animate-spin text-[var(--accent)]" />}
              </div>

              {payloadState === 'missing' && (
                <p className="text-[11px] text-amber-300 flex items-center gap-1.5">
                  <AlertCircle className="w-3.5 h-3.5" /> Payload is no longer available (evicted under the retention bound, or from before a restart).
                </p>
              )}
              {payloadState === 'error' && (
                <p className="text-[11px] text-rose-300 flex items-center gap-1.5">
                  <AlertCircle className="w-3.5 h-3.5" /> {payloadError}
                </p>
              )}
              {payloadState === 'loaded' && (
                <>
                  <div className="flex items-center gap-1.5 text-[11px] text-gray-400">
                    <ImageIcon className="w-3.5 h-3.5" /> {describePayload(payload)}
                  </div>
                  {imageUrl ? (
                    <img
                      src={imageUrl}
                      alt="Step payload"
                      className="rounded-lg border border-[var(--border-subtle)] max-h-72 w-full object-contain bg-black"
                    />
                  ) : (
                    <pre className="p-2 rounded-lg bg-[var(--bg-app)] border border-[var(--border-subtle)] text-gray-300 font-mono text-[10px] whitespace-pre-wrap break-all max-h-60 overflow-y-auto leading-relaxed">
                      {formatPayloadPreview(payload)}
                    </pre>
                  )}
                </>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
