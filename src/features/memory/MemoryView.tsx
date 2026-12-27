// Semantic Long-Term Memory Explorer

import React, { useState, useEffect, useCallback } from 'react';
import { Database, Plus, Trash2, Search, Sparkles } from 'lucide-react';
import { tauriService } from '../../services/tauri';
import { safeInvoke } from '../../services/tauriBridge';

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

  const refresh = useCallback(async () => {
    try {
      const list = await tauriService.getMemories();
      setMemories(list);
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

  const handleAddMemory = async () => {
    if (!newKey.trim() || !newValue.trim()) return;
    const item = { key: newKey.trim(), value: newValue.trim() };
    setMemories((prev) => [...prev.filter((m) => m.key !== item.key), item]);
    setError(null);
    try {
      await tauriService.rememberMemory(item.key, item.value);
    } catch (e: unknown) {
      // Re-fetch the authoritative list instead of restoring the snapshot
      // taken before this write: with overlapping writes the stale
      // snapshot erased a newer, successful change.
      const message = String(e);
      await refresh();
      setError(message);
      return;
    }
    setNewKey('');
    setNewValue('');
  };

  const handleClearAll = async () => {
    try {
      await safeInvoke<number>('clear_memories');
      setMemories([]);
      setError(null);
    } catch (e: unknown) {
      setError(String(e));
    }
  };

  const filtered = memories.filter(
    (m) =>
      m.key.toLowerCase().includes(searchQuery.toLowerCase()) ||
      m.value.toLowerCase().includes(searchQuery.toLowerCase())
  );

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200 p-6 space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
            <Database className="w-5 h-5 text-violet-400" />
            Semantic Long-Term Memory
          </h2>
          <p className="text-xs text-gray-400 mt-0.5">
            Key-value facts and context stored by Dex across executions.
          </p>
        </div>
        {memories.length > 0 && (
          <button
            onClick={() => void handleClearAll()}
            className="px-3 py-1.5 rounded-xl bg-rose-600/15 hover:bg-rose-600/25 border border-rose-500/30 text-rose-300 text-xs font-medium flex items-center gap-1.5"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Clear All
          </button>
        )}
      </div>

      {error && (
        <p className="text-xs text-rose-300 px-3 py-2 rounded-xl bg-rose-600/10 border border-rose-500/40">
          {error}
        </p>
      )}
      {loading && <p className="text-xs text-gray-500">Loading memories…</p>}
      {!loading && !error && memories.length === 0 && (
        <p className="text-xs text-gray-500">
          No memories stored yet. Add one above, or ask Dex to remember a fact.
        </p>
      )}

      {/* Add New Memory */}
      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <h3 className="text-xs font-semibold text-gray-300">Add New Memory</h3>
        <div className="flex items-center gap-2">
          <input
            type="text"
            maxLength={256}
            placeholder="Key (e.g. project_root)"
            value={newKey}
            onChange={(e) => setNewKey(e.target.value)}
            className="w-1/3 px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-xs text-gray-200 focus:outline-none focus:border-violet-500"
          />
          <input
            type="text"
            maxLength={10000}
            placeholder="Value / Fact"
            value={newValue}
            onChange={(e) => setNewValue(e.target.value)}
            className="flex-1 px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-xs text-gray-200 focus:outline-none focus:border-violet-500"
          />
          <button
            onClick={handleAddMemory}
            disabled={!newKey.trim() || !newValue.trim()}
            className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 text-white text-xs font-medium transition-colors disabled:opacity-40"
          >
            <Plus className="w-4 h-4" />
            Save
          </button>
        </div>
      </div>

      {/* Search Bar */}
      <div className="relative">
        <Search className="w-4 h-4 text-gray-500 absolute left-3.5 top-3" />
        <input
          type="text"
          placeholder="Filter memories..."
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          className="w-full pl-10 pr-4 py-2.5 rounded-xl bg-[#141522] border border-[#24263a] text-xs text-gray-200 focus:outline-none focus:border-violet-500"
        />
      </div>

      {/* Memory List */}
      <div className="flex-1 overflow-y-auto space-y-2">
        {filtered.map((item) => (
          <div
            key={item.key}
            className="p-3.5 rounded-xl bg-[#141522] border border-[#24263a] flex items-center justify-between hover:border-[#343750] transition-colors"
          >
            <div>
              <span className="font-mono text-xs font-semibold text-violet-300">
                {item.key}
              </span>
              <p className="text-xs text-gray-300 mt-0.5">{item.value}</p>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                onClick={() => {
                  setNewKey(item.key);
                  setNewValue(item.value);
                }}
                className="px-2 py-1 rounded-lg bg-[#1c1d2e] hover:bg-violet-600/20 text-[11px] text-gray-300 hover:text-violet-200 transition-colors"
                title="Edit memory"
              >
                Edit
              </button>
              <button
              onClick={async () => {
                // Delete by key, not filtered-list index (the old index-based
                // removal deleted the wrong memory while a search filter
                // was active, diverging UI from backend).
                const removed = item;
                setMemories((prev) => prev.filter((m) => m.key !== removed.key));
                setError(null);
                try {
                  await tauriService.forgetMemory(removed.key);
                } catch (e: unknown) {
                  // Re-fetch rather than restoring the pre-delete snapshot
                  // (a concurrent successful change would be erased).
                  const message = String(e);
                  await refresh();
                  setError(message);
                }
              }}
              title="Delete memory"
              className="p-1.5 text-gray-500 hover:text-rose-400 hover:bg-[#202235] rounded-lg transition-colors cursor-pointer"
            >
              <Trash2 className="w-4 h-4" />
            </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
};
