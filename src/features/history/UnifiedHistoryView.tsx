// Unified History View
// One searchable list for Chats, Dictations, Task runs, and Meetings with filters.
// Full chat actions preserved: open, rename, pin, archive/restore, delete.

import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Archive,
  ArchiveRestore,
  Check,
  Copy,
  History as HistoryIcon,
  MessageSquare,
  Mic,
  Pencil,
  Pin,
  PinOff,
  Play,
  RefreshCw,
  Search,
  Trash2,
  Users,
  X,
} from 'lucide-react';
import { useConversationStore } from '../../stores/conversationStore';
import { useChatStore } from '../../stores/chatStore';
import { useExecutionStore } from '../../stores/executionStore';
import { tauriService } from '../../services/tauri';
import { safeInvoke } from '../../services/tauriBridge';
import type { ConversationRecord } from '../../types/conversations';
import type { ExecutionSummary } from '../../types/execution';
import {
  Button,
  Dialog,
  EmptyState,
  ErrorBanner,
  IconButton,
  Input,
  SectionHeading,
  StatusDot,
  useToastStore,
} from '../../components/ui';
import { formatDurationMs, statusTone } from './historyUtils';

type HistoryFilter = 'all' | 'chats' | 'dictations' | 'runs' | 'meetings';

interface DictationEntry {
  id: string;
  timestamp_ms: number;
  raw_text: string;
  final_text: string;
  app_name?: string;
}

interface MeetingEntry {
  id: string;
  title: string;
  created_at_ms: number;
  notes?: string;
  segments?: Array<{ speaker?: string; text: string }>;
}

type UnifiedRow =
  | { kind: 'chat'; id: string; timestamp: number; title: string; subtitle: string; raw: ConversationRecord }
  | { kind: 'dictation'; id: string; timestamp: number; title: string; subtitle: string; raw: DictationEntry }
  | { kind: 'run'; id: string; timestamp: number; title: string; subtitle: string; raw: ExecutionSummary }
  | { kind: 'meeting'; id: string; timestamp: number; title: string; subtitle: string; raw: MeetingEntry };

interface UnifiedHistoryViewProps {
  onOpenChat: () => void;
  onOpenMeetings: () => void;
}

const FILTERS: Array<{ id: HistoryFilter; label: string }> = [
  { id: 'all', label: 'All' },
  { id: 'chats', label: 'Chats' },
  { id: 'dictations', label: 'Dictations' },
  { id: 'runs', label: 'Task runs' },
  { id: 'meetings', label: 'Meetings' },
];

function formatTime(ms: number): string {
  const diff = Date.now() - ms;
  const mins = Math.floor(diff / 60000);
  if (mins < 1) return 'Just now';
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  const days = Math.floor(hrs / 24);
  if (days < 7) return `${days}d ago`;
  return new Date(ms).toLocaleDateString();
}

export const UnifiedHistoryView: React.FC<UnifiedHistoryViewProps> = ({
  onOpenChat,
  onOpenMeetings,
}) => {
  const {
    conversations,
    showArchived,
    setShowArchived,
    fetchConversations,
    renameConversation,
    pinConversation,
    archiveConversation,
    deleteConversation,
  } = useConversationStore();
  const openConversation = useChatStore((s) => s.openConversation);
  const startNewChat = useChatStore((s) => s.startNewChat);
  const loadExecution = useExecutionStore((s) => s.loadExecution);
  const pushToast = useToastStore((s) => s.push);

  const [filter, setFilter] = useState<HistoryFilter>('all');
  const [query, setQuery] = useState('');
  const [dictations, setDictations] = useState<DictationEntry[]>([]);
  const [runs, setRuns] = useState<ExecutionSummary[]>([]);
  const [meetings, setMeetings] = useState<MeetingEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [editingChatId, setEditingChatId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState('');
  const [deleteTarget, setDeleteTarget] = useState<ConversationRecord | null>(null);
  const [expandedDictationId, setExpandedDictationId] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError(null);
    const errors: string[] = [];
    await Promise.all([
      fetchConversations(showArchived).catch((e) => errors.push(`Chats: ${String(e)}`)),
      safeInvoke<DictationEntry[]>('search_dictation_history', { query: '', limit: 100 })
        .then((res) => setDictations(Array.isArray(res) ? res : []))
        .catch((e) => errors.push(`Dictations: ${String(e)}`)),
      tauriService
        .getExecutionHistory(100)
        .then((res) => setRuns(Array.isArray(res) ? res : []))
        .catch((e) => errors.push(`Task runs: ${String(e)}`)),
      safeInvoke<MeetingEntry[]>('list_meetings', { query: '' })
        .then((res) => setMeetings(Array.isArray(res) ? res : []))
        .catch((e) => errors.push(`Meetings: ${String(e)}`)),
    ]);
    if (errors.length > 0) setError(errors.join(' · '));
    setLoading(false);
  }, [fetchConversations, showArchived]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const rows = useMemo<UnifiedRow[]>(() => {
    const out: UnifiedRow[] = [];

    if (filter === 'all' || filter === 'chats') {
      for (const c of conversations) {
        if (!showArchived && c.archived) continue;
        out.push({
          kind: 'chat',
          id: `chat:${c.id}`,
          timestamp: c.updated_at_ms || c.created_at_ms,
          title: c.title || 'Untitled chat',
          subtitle: c.archived
            ? 'Archived'
            : c.pinned
              ? `Pinned${c.preview ? ` · ${c.preview}` : ''}`
              : c.preview || '',
          raw: c,
        });
      }
    }

    if (filter === 'all' || filter === 'dictations') {
      for (const d of dictations) {
        out.push({
          kind: 'dictation',
          id: `dictation:${d.id}`,
          timestamp: d.timestamp_ms,
          title: d.final_text || d.raw_text || '(empty dictation)',
          subtitle: d.app_name ? `Dictated in ${d.app_name}` : 'Dictation',
          raw: d,
        });
      }
    }

    if (filter === 'all' || filter === 'runs') {
      for (const r of runs) {
        const dur = r.duration_ms != null ? formatDurationMs(r.duration_ms) : '';
        out.push({
          kind: 'run',
          id: `run:${r.id}`,
          timestamp: r.created_at_ms ?? 0,
          title: r.goal || r.id,
          subtitle: [r.status, dur, r.step_count ? `${r.step_count} steps` : '']
            .filter(Boolean)
            .join(' · '),
          raw: r,
        });
      }
    }

    if (filter === 'all' || filter === 'meetings') {
      for (const m of meetings) {
        const segCount = m.segments?.length ?? 0;
        out.push({
          kind: 'meeting',
          id: `meeting:${m.id}`,
          timestamp: m.created_at_ms,
          title: m.title || 'Untitled meeting',
          subtitle: `Meeting · ${segCount} segment${segCount === 1 ? '' : 's'}`,
          raw: m,
        });
      }
    }

    const q = query.trim().toLowerCase();
    const filtered = q
      ? out.filter(
          (row) =>
            row.title.toLowerCase().includes(q) ||
            row.subtitle.toLowerCase().includes(q) ||
            (row.kind === 'dictation' && row.raw.raw_text.toLowerCase().includes(q)) ||
            (row.kind === 'meeting' && (row.raw.notes || '').toLowerCase().includes(q))
        )
      : out;

    // Pinned chats stay at top when viewing Chats/All
    return filtered.sort((a, b) => {
      const aPin = a.kind === 'chat' && a.raw.pinned && !a.raw.archived ? 1 : 0;
      const bPin = b.kind === 'chat' && b.raw.pinned && !b.raw.archived ? 1 : 0;
      if (aPin !== bPin) return bPin - aPin;
      return b.timestamp - a.timestamp;
    });
  }, [conversations, dictations, runs, meetings, filter, query, showArchived]);

  const handleRenameSubmit = async (id: string) => {
    try {
      await renameConversation(id, editTitle.trim() || 'Untitled chat');
      setEditingChatId(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleCopy = (text: string) => {
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      void navigator.clipboard.writeText(text).then(() => pushToast('Copied', 'success'));
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-4">
      <div className="max-w-4xl mx-auto space-y-3">
        <SectionHeading
          title="History"
          action={
            <div className="flex items-center gap-2">
              <span className="text-[12px] text-[var(--text-muted)]">
                {rows.length} item{rows.length === 1 ? '' : 's'}
              </span>
              <Button
                size="sm"
                variant="secondary"
                leftIcon={<RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />}
                onClick={() => void loadAll()}
              >
                Refresh
              </Button>
            </div>
          }
        />

        {/* Search + Filter bar */}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-1" role="tablist" aria-label="History filter">
            {FILTERS.map((f) => (
              <button
                key={f.id}
                type="button"
                role="tab"
                aria-selected={filter === f.id}
                onClick={() => setFilter(f.id)}
                className={`h-7 px-2.5 rounded-[4px] text-[12px] transition-colors cursor-pointer ${
                  filter === f.id
                    ? 'bg-[var(--bg-hover)] text-[var(--text-primary)] font-semibold'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'
                }`}
              >
                {f.label}
              </button>
            ))}
            {(filter === 'all' || filter === 'chats') && (
              <button
                type="button"
                aria-pressed={showArchived}
                onClick={() => setShowArchived(!showArchived)}
                className={`h-7 px-2.5 rounded-[4px] text-[12px] ml-1 border transition-colors cursor-pointer ${
                  showArchived
                    ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent)]'
                    : 'border-transparent text-[var(--text-muted)] hover:bg-[var(--bg-hover)]'
                }`}
              >
                Archived
              </button>
            )}
          </div>

          <div className="w-full sm:w-64">
            <Input
              leftSlot={<Search className="w-3.5 h-3.5" />}
              placeholder="Search history..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              aria-label="Search history"
            />
          </div>
        </div>

        {error && <ErrorBanner message={error} onDismiss={() => setError(null)} />}

        {loading && rows.length === 0 ? (
          <p className="text-[12px] text-[var(--text-muted)] py-6">Loading history...</p>
        ) : rows.length === 0 ? (
          <EmptyState
            icon={<HistoryIcon className="w-5 h-5" />}
            title={query ? 'No matching items' : 'No history yet'}
            action={
              query ? (
                <Button size="sm" variant="secondary" onClick={() => setQuery('')}>
                  Clear search
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="primary"
                  onClick={() => {
                    startNewChat();
                    onOpenChat();
                  }}
                >
                  New chat
                </Button>
              )
            }
          />
        ) : (
          <div
            role="list"
            aria-label="History items"
            className="divide-y divide-[var(--border-subtle)] border-t border-b border-[var(--border-subtle)]"
          >
            {rows.map((row) => {
              if (row.kind === 'chat') {
                const c = row.raw;
                const isEditing = editingChatId === c.id;
                return (
                  <div
                    key={row.id}
                    role="listitem"
                    className="group flex items-center gap-3 px-2 py-2 min-h-[44px] hover:bg-[var(--bg-hover)] transition-colors"
                  >
                    <MessageSquare className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
                    <div className="flex-1 min-w-0">
                      {isEditing ? (
                        <div className="flex items-center gap-1.5">
                          <input
                            autoFocus
                            value={editTitle}
                            onChange={(e) => setEditTitle(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter') void handleRenameSubmit(c.id);
                              if (e.key === 'Escape') setEditingChatId(null);
                            }}
                            aria-label="Rename chat"
                            className="flex-1 h-7 px-2 rounded-[4px] bg-[var(--bg-input)] border border-[var(--accent-border)] text-[14px] text-[var(--text-primary)] outline-none"
                          />
                          <IconButton
                            size="sm"
                            aria-label="Save name"
                            onClick={() => void handleRenameSubmit(c.id)}
                          >
                            <Check className="w-3.5 h-3.5" />
                          </IconButton>
                          <IconButton
                            size="sm"
                            aria-label="Cancel rename"
                            onClick={() => setEditingChatId(null)}
                          >
                            <X className="w-3.5 h-3.5" />
                          </IconButton>
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={async () => {
                            await openConversation(c.id);
                            onOpenChat();
                          }}
                          className="w-full text-left cursor-pointer min-w-0"
                        >
                          <div className="flex items-center gap-1.5 min-w-0">
                            {c.pinned && !c.archived && (
                              <Pin className="w-3 h-3 text-[var(--accent)] shrink-0" />
                            )}
                            <span className="text-[14px] text-[var(--text-primary)] truncate">
                              {row.title}
                            </span>
                          </div>
                          {row.subtitle && (
                            <div className="text-[12px] text-[var(--text-muted)] truncate">
                              {row.subtitle}
                            </div>
                          )}
                        </button>
                      )}
                    </div>

                    <div className="flex items-center gap-0.5 shrink-0">
                      {!isEditing && (
                        <>
                          <span className="text-[12px] text-[var(--text-muted)] mr-1.5 tabular-nums">
                            {formatTime(row.timestamp)}
                          </span>
                          <IconButton
                            size="sm"
                            aria-label={c.pinned ? 'Unpin chat' : 'Pin chat'}
                            title={c.pinned ? 'Unpin' : 'Pin'}
                            onClick={() => void pinConversation(c.id, !c.pinned)}
                          >
                            {c.pinned ? <PinOff className="w-3.5 h-3.5" /> : <Pin className="w-3.5 h-3.5" />}
                          </IconButton>
                          <IconButton
                            size="sm"
                            aria-label="Rename chat"
                            title="Rename"
                            onClick={() => {
                              setEditingChatId(c.id);
                              setEditTitle(c.title);
                            }}
                          >
                            <Pencil className="w-3.5 h-3.5" />
                          </IconButton>
                          <IconButton
                            size="sm"
                            aria-label={c.archived ? 'Restore chat' : 'Archive chat'}
                            title={c.archived ? 'Restore' : 'Archive'}
                            onClick={() => void archiveConversation(c.id, !c.archived)}
                          >
                            {c.archived ? (
                              <ArchiveRestore className="w-3.5 h-3.5" />
                            ) : (
                              <Archive className="w-3.5 h-3.5" />
                            )}
                          </IconButton>
                          <IconButton
                            size="sm"
                            aria-label="Delete chat"
                            title="Delete"
                            onClick={() => setDeleteTarget(c)}
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </IconButton>
                        </>
                      )}
                    </div>
                  </div>
                );
              }

              if (row.kind === 'dictation') {
                const d = row.raw;
                const expanded = expandedDictationId === d.id;
                return (
                  <div key={row.id} role="listitem" className="px-2 py-2 hover:bg-[var(--bg-hover)] transition-colors">
                    <div className="flex items-center gap-3 min-h-[28px]">
                      <Mic className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
                      <button
                        type="button"
                        onClick={() => setExpandedDictationId(expanded ? null : d.id)}
                        className="flex-1 min-w-0 text-left cursor-pointer"
                      >
                        <div className="text-[14px] text-[var(--text-primary)] truncate">
                          {row.title}
                        </div>
                        <div className="text-[12px] text-[var(--text-muted)] truncate">
                          {row.subtitle}
                        </div>
                      </button>
                      <span className="text-[12px] text-[var(--text-muted)] tabular-nums shrink-0">
                        {formatTime(row.timestamp)}
                      </span>
                      <IconButton
                        size="sm"
                        aria-label="Copy dictation"
                        onClick={() => handleCopy(d.final_text || d.raw_text)}
                      >
                        <Copy className="w-3.5 h-3.5" />
                      </IconButton>
                    </div>
                    {expanded && d.raw_text && d.raw_text !== d.final_text && (
                      <div className="mt-1.5 ml-7 pl-2.5 border-l border-[var(--border-strong)] text-[12px] text-[var(--text-muted)] break-words">
                        Raw: {d.raw_text}
                      </div>
                    )}
                  </div>
                );
              }

              if (row.kind === 'run') {
                const r = row.raw;
                const tone = statusTone(r.status);
                const dotTone =
                  tone === 'success'
                    ? 'success'
                    : tone === 'error'
                      ? 'error'
                      : tone === 'warning'
                        ? 'warning'
                        : 'neutral';
                return (
                  <div
                    key={row.id}
                    role="listitem"
                    className="flex items-center gap-3 px-2 py-2 min-h-[44px] hover:bg-[var(--bg-hover)] transition-colors"
                  >
                    <StatusDot tone={dotTone} />
                    <button
                      type="button"
                      onClick={async () => {
                        await loadExecution(r.id);
                        window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: 'graph' }));
                      }}
                      className="flex-1 min-w-0 text-left cursor-pointer"
                    >
                      <div className="text-[14px] text-[var(--text-primary)] truncate">
                        {row.title}
                      </div>
                      <div className="text-[12px] text-[var(--text-muted)] truncate">
                        {row.subtitle}
                      </div>
                    </button>
                    <span className="text-[12px] text-[var(--text-muted)] tabular-nums shrink-0">
                      {formatTime(row.timestamp)}
                    </span>
                    <IconButton
                      size="sm"
                      aria-label="Inspect run"
                      onClick={async () => {
                        await loadExecution(r.id);
                        window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: 'graph' }));
                      }}
                    >
                      <Play className="w-3.5 h-3.5" />
                    </IconButton>
                  </div>
                );
              }

              return (
                <button
                  key={row.id}
                  type="button"
                  role="listitem"
                  onClick={onOpenMeetings}
                  className="w-full flex items-center gap-3 px-2 py-2 min-h-[44px] text-left hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
                >
                  <Users className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
                  <div className="flex-1 min-w-0">
                    <div className="text-[14px] text-[var(--text-primary)] truncate">
                      {row.title}
                    </div>
                    <div className="text-[12px] text-[var(--text-muted)] truncate">
                      {row.subtitle}
                    </div>
                  </div>
                  <span className="text-[12px] text-[var(--text-muted)] tabular-nums shrink-0">
                    {formatTime(row.timestamp)}
                  </span>
                </button>
              );
            })}
          </div>
        )}
      </div>

      {/* Delete confirmation */}
      <Dialog
        open={Boolean(deleteTarget)}
        onClose={() => setDeleteTarget(null)}
        titleId="delete-chat-title"
        lightDismiss
      >
        <div className="space-y-3">
          <h3 id="delete-chat-title" className="text-[18px] font-semibold">
            Delete chat?
          </h3>
          <p className="text-[14px] text-[var(--text-secondary)]">
            &ldquo;{deleteTarget?.title}&rdquo; will be removed permanently.
          </p>
          <div className="flex justify-end gap-2 pt-2">
            <Button size="sm" variant="secondary" onClick={() => setDeleteTarget(null)}>
              Cancel
            </Button>
            <Button
              size="sm"
              variant="danger"
              onClick={async () => {
                if (!deleteTarget) return;
                try {
                  await deleteConversation(deleteTarget.id);
                  setDeleteTarget(null);
                } catch (e) {
                  setError(String(e));
                }
              }}
            >
              Delete
            </Button>
          </div>
        </div>
      </Dialog>
    </div>
  );
};
