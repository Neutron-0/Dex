// Conversation Store — Authoritative Conversation History & Selection
// Backed by SQLite in Tauri and mirrored in browser mocks via safeInvoke.

import { create } from 'zustand';
import { safeInvoke } from '../services/tauriBridge';
import type {
  ConversationMessageRecord,
  ConversationRecord,
  ConversationWithMessages,
} from '../types/conversations';
import type { ChatMessage } from './chatStore';

interface ConversationStoreState {
  conversations: ConversationRecord[];
  activeConversationId: string | null;
  loading: boolean;
  error: string | null;
  searchQuery: string;
  showArchived: boolean;

  setSearchQuery: (q: string) => void;
  setShowArchived: (show: boolean) => void;
  fetchConversations: (includeArchived?: boolean) => Promise<void>;
  createConversation: (title?: string) => Promise<ConversationRecord>;
  ensureActiveConversation: (titleHint?: string) => Promise<string>;
  loadConversation: (id: string) => Promise<ConversationWithMessages | null>;
  startNewConversation: () => void;
  renameConversation: (id: string, title: string) => Promise<void>;
  pinConversation: (id: string, pinned: boolean) => Promise<void>;
  archiveConversation: (id: string, archived: boolean) => Promise<void>;
  deleteConversation: (id: string) => Promise<void>;
  persistMessage: (conversationId: string, msg: ChatMessage) => Promise<void>;
}

export function deriveConversationTitle(prompt: string): string {
  const cleaned = prompt.replace(/\s+/g, ' ').trim();
  if (!cleaned) return 'New conversation';
  return cleaned.length > 56 ? `${cleaned.slice(0, 56).trimEnd()}…` : cleaned;
}

export const useConversationStore = create<ConversationStoreState>((set, get) => ({
  conversations: [],
  activeConversationId: null,
  loading: false,
  error: null,
  searchQuery: '',
  showArchived: false,

  setSearchQuery: (searchQuery) => set({ searchQuery }),
  setShowArchived: (showArchived) => {
    set({ showArchived });
    void get().fetchConversations(showArchived);
  },

  fetchConversations: async (includeArchived) => {
    const inc = includeArchived ?? get().showArchived;
    set({ loading: true, error: null });
    try {
      const list = await safeInvoke<ConversationRecord[]>('list_conversations', {
        includeArchived: inc,
      });
      set({ conversations: list || [], loading: false });
    } catch (e) {
      set({ loading: false, error: String(e) });
    }
  },

  createConversation: async (title) => {
    const created = await safeInvoke<ConversationRecord>('create_conversation', {
      title: title || 'New conversation',
    });
    set((s) => ({
      activeConversationId: created.id,
      conversations: [created, ...s.conversations.filter((c) => c.id !== created.id)],
      error: null,
    }));
    return created;
  },

  ensureActiveConversation: async (titleHint) => {
    const current = get().activeConversationId;
    if (current) return current;
    const created = await get().createConversation(
      titleHint ? deriveConversationTitle(titleHint) : 'New conversation'
    );
    return created.id;
  },

  loadConversation: async (id) => {
    set({ error: null });
    const data = await safeInvoke<ConversationWithMessages | null>('get_conversation', { id });
    if (data) {
      set({ activeConversationId: data.conversation.id });
    }
    return data;
  },

  startNewConversation: () => {
    set({ activeConversationId: null, error: null });
  },

  renameConversation: async (id, title) => {
    const trimmed = title.trim();
    if (!trimmed) throw new Error('Conversation title cannot be empty');
    await safeInvoke('rename_conversation', { id, title: trimmed });
    set((s) => ({
      conversations: s.conversations.map((c) =>
        c.id === id ? { ...c, title: trimmed, updated_at_ms: Date.now() } : c
      ),
    }));
  },

  pinConversation: async (id, pinned) => {
    await safeInvoke('pin_conversation', { id, pinned });
    set((s) => ({
      conversations: s.conversations
        .map((c) => (c.id === id ? { ...c, pinned } : c))
        .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updated_at_ms - a.updated_at_ms),
    }));
  },

  archiveConversation: async (id, archived) => {
    await safeInvoke('archive_conversation', { id, archived });
    if (get().activeConversationId === id && archived) {
      set({ activeConversationId: null });
    }
    await get().fetchConversations();
  },

  deleteConversation: async (id) => {
    await safeInvoke('delete_conversation', { id });
    set((s) => ({
      conversations: s.conversations.filter((c) => c.id !== id),
      activeConversationId: s.activeConversationId === id ? null : s.activeConversationId,
    }));
  },

  persistMessage: async (conversationId, msg) => {
    try {
      const payload: Omit<ConversationMessageRecord, 'conversation_id'> = {
        id: msg.id,
        role: msg.role,
        content: msg.content,
        timestamp_ms: msg.timestamp,
        execution_id: msg.executionId ?? null,
        status: msg.status ?? null,
        steps_json: msg.steps ? JSON.stringify(msg.steps) : null,
      };
      await safeInvoke('upsert_conversation_message', {
        conversationId,
        message: payload,
      });
      set((s) => ({
        conversations: s.conversations.map((c) =>
          c.id === conversationId
            ? {
                ...c,
                updated_at_ms: Math.max(c.updated_at_ms, msg.timestamp),
                preview: msg.content ? msg.content.slice(0, 100) : c.preview,
              }
            : c
        ),
      }));
    } catch (e) {
      console.warn('Failed to persist conversation message:', e);
    }
  },
}));
