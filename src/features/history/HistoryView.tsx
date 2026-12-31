// Execution History: browse past runs (persisted summaries), then replay
// one into the Graph/Inspector via loadExecution. Previously the history
// IPC existed with zero UI callers — yesterday's approvals/clicks were
// unbrowseable after a restart.

import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { AlertCircle, Clock, Eye, Loader2, Play, RefreshCw, Search } from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { useExecutionStore } from '../../stores/executionStore';
import type { ExecutionSummary } from '../../types/execution';
import {
  filterHistoryByQuery,
  formatDurationMs,
  formatHistoryDate,
  statusTone,
} from './historyUtils';

export const HistoryView: React.FC = () => {
  const loadExecution = useExecutionStore((s) => s.loadExecution);
  const startExecution = useExecutionStore((s) => s.startExecution);
  const isExecuting = useExecutionStore((s) => s.isExecuting);
  const [items, setItems] = useState<ExecutionSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState('');
  const [openingId, setOpeningId] = useState<string | null>(null);
  const [rerunningId, setRerunningId] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const history = await tauriService.getExecutionHistory(100);
      setItems(history);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const visible = useMemo(() => filterHistoryByQuery(items, query), [items, query]);

  const handleOpen = async (id: string) => {
    setOpeningId(id);
    setError(null);
    try {
      await loadExecution(id);
      window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: 'graph' }));
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setOpeningId(null);
    }
  };

  // Re-run a past goal as a *new* execution. This is user-initiated only;
  // the normal plan/approval flow still gates every actuating step, so a
  // replayed goal cannot bypass Tier-3 approval.
  const handleRerun = async (item: ExecutionSummary) => {
    if (isExecuting) return;
    setRerunningId(item.id);
    setError(null);
    try {
      // Preserve dry-run intent: replaying a preview entry must not
      // silently become a live run.
      await startExecution(item.goal, item.dry_run ?? false);
      window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: 'chat' }));
      await refresh();
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setRerunningId(null);
    }
  };

  return (
    <div className="h-full overflow-y-auto p-4 space-y-3">
      <div className="flex items-center gap-2">
        <h2 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
          <Clock className="w-4 h-4 text-[var(--accent)]" /> Execution History
        </h2>
        <span className="text-[11px] text-[var(--text-muted)]">{items.length} runs</span>
        <div className="flex-1" />
        <div className="relative">
          <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)]" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search goal, status, id…"
            className="pl-8 pr-3 py-1.5 rounded-lg bg-[var(--bg-input)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)] outline-none focus:border-[var(--accent-border)]/60 w-56"
          />
        </div>
        <button
          onClick={() => void refresh()}
          disabled={loading}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-input)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-secondary)] disabled:opacity-50"
        >
          {loading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <RefreshCw className="w-3.5 h-3.5" />}
          Refresh
        </button>
      </div>

      {error && (
        <div className="flex items-center gap-2 px-3 py-2 rounded-lg bg-rose-600/15 border border-rose-500/40 text-rose-300 text-xs">
          <AlertCircle className="w-4 h-4 shrink-0" /> {error}
        </div>
      )}

      {loading && items.length === 0 ? (
        <p className="text-xs text-[var(--text-muted)] flex items-center gap-2">
          <Loader2 className="w-4 h-4 animate-spin" /> Loading execution history…
        </p>
      ) : visible.length === 0 ? (
        <p className="text-xs text-[var(--text-muted)]">
          {items.length === 0
            ? 'No executions recorded yet. Runs you start from Chat will appear here.'
            : 'No executions match your search.'}
        </p>
      ) : (
        <div className="space-y-1.5">
          {visible.map((item) => (
            <div key={item.id} className="flex items-stretch gap-1.5">
              <button
                onClick={() => void handleOpen(item.id)}
                disabled={openingId === item.id || isExecuting}
                className="flex-1 flex items-center gap-3 px-3 py-2.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-left transition-colors disabled:opacity-60"
                title={
                  isExecuting
                    ? 'Finish or cancel the running execution before opening a past run'
                    : 'Open this execution in the Graph'
                }
              >
                <span className={`px-2 py-0.5 rounded-full border text-[10px] font-semibold capitalize shrink-0 ${statusTone(item.status)}`}>
                  {item.status.replace(/_/g, ' ')}
                </span>
                {item.dry_run && (
                  <span className="px-2 py-0.5 rounded-full border bg-amber-600/20 text-amber-300 border-amber-500/40 text-[10px] font-semibold shrink-0">
                    Dry run
                  </span>
                )}
                <span className="flex-1 min-w-0">
                  <span className="block text-xs text-[var(--text-primary)] truncate">{item.goal}</span>
                  <span className="block text-[10px] text-[var(--text-muted)]">
                    {formatHistoryDate(item.created_at_ms)} · {item.step_count} steps · {formatDurationMs(item.duration_ms)}
                    {item.has_error ? ' · has errors' : ''}
                  </span>
                </span>
                {openingId === item.id ? (
                  <Loader2 className="w-4 h-4 animate-spin text-[var(--accent)] shrink-0" />
                ) : (
                  <Eye className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
                )}
              </button>
              <button
                onClick={() => void handleRerun(item)}
                disabled={isExecuting || rerunningId === item.id}
                title={
                  isExecuting
                    ? 'An execution is already running'
                    : 'Run this goal again as a new execution (approvals still apply)'
                }
                className="px-2.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-emerald-300 disabled:opacity-40 disabled:hover:text-[var(--text-secondary)] shrink-0"
              >
                {rerunningId === item.id ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <Play className="w-4 h-4" />
                )}
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
