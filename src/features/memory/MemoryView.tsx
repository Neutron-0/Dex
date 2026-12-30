// Personal Memory View
// Browse, search, add, edit, and remove facts Dex remembers across conversations.

import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { Check, Database, Pencil, Plus, Search, ShieldCheck, Trash2, X } from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { safeInvoke } from '../../services/tauriBridge';
import {
  Button,
  Dialog,
  EmptyState,
  ErrorBanner,
  IconButton,
  Input,
  SectionHeading,
} from '../../components/ui';

interface MemoryItem {
  key: string;
  value: string;
}

export const MemoryView: React.FC = () => {
  const [memories, setMemories] = useState<MemoryItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [newKey, setNewKey] = useState('');
  const [newValue, setNewValue] = useState('');
  const [editingKey, setEditingKey] = useState<string | null>(null);
  const [editingValue, setEditingValue] = useState('');
  const [confirmClear, setConfirmClear] = useState(false);

  const refresh = useCallback(async () => {
    try {
      const list = await tauriService.getMemories();
      setMemories(list || []);
      setError(null);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleAddMemory = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newKey.trim() || !newValue.trim()) return;
    const item = { key: newKey.trim(), value: newValue.trim() };
    setMemories((prev) => [...prev.filter((m) => m.key !== item.key), item]);
    setError(null);
    try {
      await tauriService.rememberMemory(item.key, item.value);
      setNewKey('');
      setNewValue('');
    } catch (err: unknown) {
      await refresh();
      setError(String(err));
    }
  };

  const handleSaveEdit = async (key: string) => {
    if (!editingValue.trim()) return;
    try {
      await tauriService.rememberMemory(key, editingValue.trim());
      setMemories((prev) =>
        prev.map((m) => (m.key === key ? { ...m, value: editingValue.trim() } : m))
      );
      setEditingKey(null);
      setError(null);
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleForget = async (key: string) => {
    try {
      await tauriService.forgetMemory(key);
      setMemories((prev) => prev.filter((m) => m.key !== key));
      setError(null);
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const handleClearAll = async () => {
    try {
      await safeInvoke<number>('clear_memories');
      setMemories([]);
      setConfirmClear(false);
      setError(null);
    } catch (err: unknown) {
      setError(String(err));
    }
  };

  const filtered = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return memories;
    return memories.filter(
      (m) => m.key.toLowerCase().includes(q) || m.value.toLowerCase().includes(q)
    );
  }, [memories, searchQuery]);

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-3xl mx-auto space-y-6">
        <SectionHeading
          title="Memory"
          description="Facts, preferences, and context Dex remembers locally to personalize assistance."
          action={
            memories.length > 0 && (
              <Button
                variant="danger"
                size="sm"
                leftIcon={<Trash2 className="w-3.5 h-3.5" />}
                onClick={() => setConfirmClear(true)}
              >
                Clear All
              </Button>
            )
          }
        />

        <div className="flex items-start gap-3 p-3.5 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs text-[var(--text-secondary)]">
          <ShieldCheck className="w-4 h-4 text-[var(--success)] shrink-0 mt-0.5" />
          <span>
            Memories stay on your PC in local SQLite storage. Passwords, API keys, and tokens are automatically blocked from being saved here.
          </span>
        </div>

        {error && <ErrorBanner message={error} onDismiss={() => setError(null)} />}

        {/* Add Memory */}
        <form
          onSubmit={handleAddMemory}
          className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3"
        >
          <div className="text-[13px] font-medium text-[var(--text-primary)]">
            Remember something new
          </div>
          <div className="flex flex-col sm:flex-row gap-2">
            <div className="sm:w-56 shrink-0">
              <Input
                maxLength={256}
                placeholder="Label (e.g. preferred_editor)"
                value={newKey}
                onChange={(e) => setNewKey(e.target.value)}
              />
            </div>
            <Input
              maxLength={2000}
              placeholder="Detail (e.g. I prefer concise bullet-point summaries)"
              value={newValue}
              onChange={(e) => setNewValue(e.target.value)}
            />
            <Button
              type="submit"
              variant="primary"
              leftIcon={<Plus className="w-3.5 h-3.5" />}
              disabled={!newKey.trim() || !newValue.trim()}
            >
              Save
            </Button>
          </div>
        </form>

        {/* Search */}
        {memories.length > 0 && (
          <Input
            leftSlot={<Search className="w-3.5 h-3.5" />}
            placeholder="Search memories…"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            aria-label="Search memories"
          />
        )}

        {/* List */}
        {loading ? (
          <p className="text-xs text-[var(--text-muted)]">Loading memories…</p>
        ) : filtered.length === 0 ? (
          <EmptyState
            icon={<Database className="w-5 h-5" />}
            title={searchQuery ? 'No matching memories' : 'No memories stored yet'}
            description={
              searchQuery
                ? 'Try a different search query.'
                : 'Add a preference above or ask Dex to remember something in chat.'
            }
          />
        ) : (
          <div className="rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] divide-y divide-[var(--border-subtle)]">
            {filtered.map((m) => {
              const isEditing = editingKey === m.key;
              return (
                <div
                  key={m.key}
                  className="flex items-start justify-between gap-3 px-4 py-3.5"
                >
                  <div className="flex-1 min-w-0">
                    <div className="text-xs font-semibold text-[var(--text-secondary)] font-mono">{m.key}</div>
                    {isEditing ? (
                      <div className="flex items-center gap-2 mt-1.5">
                        <Input
                          autoFocus
                          value={editingValue}
                          onChange={(e) => setEditingValue(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') void handleSaveEdit(m.key);
                            if (e.key === 'Escape') setEditingKey(null);
                          }}
                        />
                        <IconButton
                          aria-label="Save memory"
                          variant="primary"
                          size="sm"
                          onClick={() => void handleSaveEdit(m.key)}
                        >
                          <Check className="w-3.5 h-3.5" />
                        </IconButton>
                        <IconButton
                          aria-label="Cancel edit"
                          size="sm"
                          onClick={() => setEditingKey(null)}
                        >
                          <X className="w-3.5 h-3.5" />
                        </IconButton>
                      </div>
                    ) : (
                      <p className="text-[13px] text-[var(--text-primary)] mt-1 break-words leading-relaxed">
                        {m.value}
                      </p>
                    )}
                  </div>
                  {!isEditing && (
                    <div className="flex items-center gap-1 shrink-0">
                      <IconButton
                        aria-label={`Edit ${m.key}`}
                        size="sm"
                        onClick={() => {
                          setEditingKey(m.key);
                          setEditingValue(m.value);
                        }}
                      >
                        <Pencil className="w-3.5 h-3.5" />
                      </IconButton>
                      <IconButton
                        aria-label={`Delete ${m.key}`}
                        size="sm"
                        onClick={() => void handleForget(m.key)}
                      >
                        <Trash2 className="w-3.5 h-3.5 text-[var(--error)]" />
                      </IconButton>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

      <Dialog
        open={confirmClear}
        onClose={() => setConfirmClear(false)}
        titleId="clear-memories-title"
      >
        <div className="space-y-4">
          <h1 id="clear-memories-title" className="text-base font-semibold text-[var(--text-primary)]">
            Clear all memories?
          </h1>
          <p className="text-[13px] text-[var(--text-secondary)]">
            This will permanently delete all {memories.length} stored facts and preferences.
          </p>
          <div className="flex justify-end gap-2">
            <Button autoFocus variant="secondary" onClick={() => setConfirmClear(false)}>
              Cancel
            </Button>
            <Button variant="danger" onClick={() => void handleClearAll()}>
              Clear All
            </Button>
          </div>
        </div>
      </Dialog>
    </div>
  );
};
