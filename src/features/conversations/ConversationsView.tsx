// Conversations Manager View
// Browse, search, pin, rename, archive, restore, and delete persisted conversations.

import React, { useEffect, useMemo, useState } from 'react';
import {
  Archive,
  ArchiveRestore,
  Check,
  MessageSquare,
  MessagesSquare,
  Pencil,
  Pin,
  PinOff,
  Plus,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import { useConversationStore } from '../../stores/conversationStore';
import { useChatStore } from '../../stores/chatStore';
import type { ConversationRecord } from '../../types/conversations';
import {
  Badge,
  Button,
  Dialog,
  EmptyState,
  ErrorBanner,
  IconButton,
  Input,
  SectionHeading,
} from '../../components/ui';

interface ConversationsViewProps {
  onOpenConversation: () => void;
}

function formatRelativeTime(ms: number): string {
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

export const ConversationsView: React.FC<ConversationsViewProps> = ({ onOpenConversation }) => {
  const {
    conversations,
    activeConversationId,
    loading,
    error,
    searchQuery,
    showArchived,
    setSearchQuery,
    setShowArchived,
    fetchConversations,
    renameConversation,
    pinConversation,
    archiveConversation,
    deleteConversation,
  } = useConversationStore();

  const openConversation = useChatStore((s) => s.openConversation);
  const startNewChat = useChatStore((s) => s.startNewChat);

  const [editingId, setEditingId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState('');
  const [deleteTarget, setDeleteTarget] = useState<ConversationRecord | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    void fetchConversations(showArchived);
  }, [fetchConversations, showArchived]);

  const filtered = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = conversations.filter((c) => (showArchived ? true : !c.archived));
    if (!q) return list;
    return list.filter(
      (c) =>
        c.title.toLowerCase().includes(q) ||
        (c.preview && c.preview.toLowerCase().includes(q))
    );
  }, [conversations, searchQuery, showArchived]);

  const pinned = filtered.filter((c) => c.pinned && !c.archived);
  const regular = filtered.filter((c) => !c.pinned || c.archived);

  const handleOpen = async (id: string) => {
    await openConversation(id);
    onOpenConversation();
  };

  const handleRenameSubmit = async (id: string) => {
    try {
      await renameConversation(id, editTitle);
      setEditingId(null);
      setActionError(null);
    } catch (e) {
      setActionError(String(e));
    }
  };

  const renderRow = (conv: ConversationRecord) => {
    const isEditing = editingId === conv.id;
    const isActive = activeConversationId === conv.id;

    return (
      <div
        key={conv.id}
        className={`group flex items-center justify-between gap-3 px-4 py-3 rounded-[var(--radius-lg)] border transition-colors ${
          isActive
            ? 'bg-[var(--accent-soft)] border-[var(--accent-border)]'
            : 'bg-[var(--bg-surface)] border-[var(--border-subtle)] hover:border-[var(--border-strong)]'
        }`}
      >
        {isEditing ? (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void handleRenameSubmit(conv.id);
            }}
            className="flex-1 flex items-center gap-2"
          >
            <Input
              autoFocus
              value={editTitle}
              onChange={(e) => setEditTitle(e.target.value)}
              aria-label="Rename conversation"
            />
            <IconButton type="submit" aria-label="Save title" variant="primary" size="sm">
              <Check className="w-3.5 h-3.5" />
            </IconButton>
            <IconButton
              aria-label="Cancel rename"
              size="sm"
              onClick={() => setEditingId(null)}
            >
              <X className="w-3.5 h-3.5" />
            </IconButton>
          </form>
        ) : (
          <>
            <button
              type="button"
              onClick={() => void handleOpen(conv.id)}
              className="flex-1 min-w-0 text-left cursor-pointer"
            >
              <div className="flex items-center gap-2">
                {conv.pinned && <Pin className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />}
                <span className="text-[14px] font-medium text-[var(--text-primary)] truncate">
                  {conv.title}
                </span>
                {conv.archived && <Badge tone="neutral">Archived</Badge>}
              </div>
              {conv.preview && (
                <p className="text-xs text-[var(--text-muted)] truncate mt-0.5">
                  {conv.preview}
                </p>
              )}
              <div className="text-[11px] text-[var(--text-muted)] mt-1 flex items-center gap-2">
                <span>{conv.message_count} message{conv.message_count === 1 ? '' : 's'}</span>
                <span>·</span>
                <span>{formatRelativeTime(conv.updated_at_ms)}</span>
              </div>
            </button>

            <div className="flex items-center gap-1 opacity-80 group-hover:opacity-100 shrink-0">
              <IconButton
                aria-label={conv.pinned ? 'Unpin conversation' : 'Pin conversation'}
                title={conv.pinned ? 'Unpin' : 'Pin'}
                size="sm"
                onClick={() => void pinConversation(conv.id, !conv.pinned)}
              >
                {conv.pinned ? <PinOff className="w-3.5 h-3.5" /> : <Pin className="w-3.5 h-3.5" />}
              </IconButton>
              <IconButton
                aria-label="Rename conversation"
                title="Rename"
                size="sm"
                onClick={() => {
                  setEditingId(conv.id);
                  setEditTitle(conv.title);
                }}
              >
                <Pencil className="w-3.5 h-3.5" />
              </IconButton>
              <IconButton
                aria-label={conv.archived ? 'Restore conversation' : 'Archive conversation'}
                title={conv.archived ? 'Restore' : 'Archive'}
                size="sm"
                onClick={() => void archiveConversation(conv.id, !conv.archived)}
              >
                {conv.archived ? (
                  <ArchiveRestore className="w-3.5 h-3.5" />
                ) : (
                  <Archive className="w-3.5 h-3.5" />
                )}
              </IconButton>
              <IconButton
                aria-label="Delete conversation"
                title="Delete"
                size="sm"
                onClick={() => setDeleteTarget(conv)}
              >
                <Trash2 className="w-3.5 h-3.5 text-[var(--error)]" />
              </IconButton>
            </div>
          </>
        )}
      </div>
    );
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-3xl mx-auto space-y-6">
        <SectionHeading
          title="Conversations"
          description="Resume, search, pin, or organize your conversations with Dex."
          action={
            <Button
              variant="primary"
              size="sm"
              leftIcon={<Plus className="w-3.5 h-3.5" />}
              onClick={() => {
                startNewChat();
                onOpenConversation();
              }}
            >
              New Chat
            </Button>
          }
        />

        {(error || actionError) && (
          <ErrorBanner
            message={error || actionError || ''}
            onDismiss={() => setActionError(null)}
          />
        )}

        <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-3">
          <div className="flex-1">
            <Input
              leftSlot={<Search className="w-3.5 h-3.5" />}
              placeholder="Search conversations…"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              aria-label="Search conversations"
            />
          </div>
          <Button
            variant={showArchived ? 'primary' : 'secondary'}
            size="md"
            leftIcon={<Archive className="w-3.5 h-3.5" />}
            onClick={() => setShowArchived(!showArchived)}
          >
            {showArchived ? 'Showing Archived' : 'Show Archived'}
          </Button>
        </div>

        {loading && conversations.length === 0 ? (
          <p className="text-xs text-[var(--text-muted)]">Loading conversations…</p>
        ) : filtered.length === 0 ? (
          <EmptyState
            icon={<MessagesSquare className="w-5 h-5" />}
            title={searchQuery ? 'No matching conversations' : 'No conversations yet'}
            description={
              searchQuery
                ? 'Try a different search term or clear your filter.'
                : 'Start a conversation with Dex and it will be saved here automatically.'
            }
            action={
              !searchQuery && (
                <Button
                  variant="primary"
                  size="sm"
                  leftIcon={<MessageSquare className="w-3.5 h-3.5" />}
                  onClick={() => {
                    startNewChat();
                    onOpenConversation();
                  }}
                >
                  Start a conversation
                </Button>
              )
            }
          />
        ) : (
          <div className="space-y-6">
            {pinned.length > 0 && (
              <section className="space-y-2">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  Pinned
                </h3>
                <div className="space-y-2">{pinned.map(renderRow)}</div>
              </section>
            )}
            {regular.length > 0 && (
              <section className="space-y-2">
                {pinned.length > 0 && (
                  <h3 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                    Recent
                  </h3>
                )}
                <div className="space-y-2">{regular.map(renderRow)}</div>
              </section>
            )}
          </div>
        )}
      </div>

      <Dialog
        open={Boolean(deleteTarget)}
        onClose={() => setDeleteTarget(null)}
        titleId="delete-conv-title"
      >
        <div className="space-y-4">
          <h1 id="delete-conv-title" className="text-base font-semibold text-[var(--text-primary)]">
            Delete conversation?
          </h1>
          <p className="text-[13px] text-[var(--text-secondary)] leading-relaxed">
            "{deleteTarget?.title}" and all of its messages will be permanently removed.
          </p>
          <div className="flex justify-end gap-2">
            <Button autoFocus variant="secondary" onClick={() => setDeleteTarget(null)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              onClick={() => {
                if (!deleteTarget) return;
                const id = deleteTarget.id;
                setDeleteTarget(null);
                void deleteConversation(id).catch((e) => setActionError(String(e)));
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
