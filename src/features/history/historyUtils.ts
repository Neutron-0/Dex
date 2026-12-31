// Pure helpers for the Execution History view (unit-tested without DOM).

import type { ExecutionSummary } from '../../types/execution';

export function filterHistoryByQuery(
  items: ExecutionSummary[],
  query: string,
): ExecutionSummary[] {
  const q = query.trim().toLowerCase();
  if (!q) return items;
  return items.filter(
    (item) =>
      item.goal.toLowerCase().includes(q) ||
      item.status.toLowerCase().includes(q) ||
      item.id.toLowerCase().includes(q),
  );
}

export function formatHistoryDate(createdAtMs: number): string {
  if (!Number.isFinite(createdAtMs) || createdAtMs <= 0) return 'Unknown date';
  return new Date(createdAtMs).toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function formatDurationMs(durationMs: number | null | undefined): string {
  if (durationMs == null || !Number.isFinite(durationMs) || durationMs < 0) return '—';
  if (durationMs < 1000) return `${Math.round(durationMs)} ms`;
  const secs = durationMs / 1000;
  if (secs < 60) return `${secs.toFixed(1)} s`;
  const mins = Math.floor(secs / 60);
  const rem = Math.round(secs % 60);
  return `${mins}m ${rem}s`;
}

export function statusTone(status: string): string {
  switch (status) {
    case 'completed':
      return 'bg-emerald-600/20 text-emerald-300 border-emerald-500/40';
    case 'failed':
      return 'bg-rose-600/20 text-rose-300 border-rose-500/40';
    case 'cancelled':
      return 'bg-neutral-600/20 text-neutral-300 border-neutral-500/40';
    case 'waiting_approval':
      return 'bg-amber-600/20 text-amber-300 border-amber-500/40';
    case 'paused':
      return 'bg-sky-600/20 text-sky-300 border-sky-500/40';
    default:
      return 'bg-[var(--accent-soft)] text-[var(--accent)] border-[var(--accent-border)]';
  }
}
