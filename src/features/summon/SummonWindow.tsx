// Standalone Always-On-Top Summon Bar Window
// Opened by global shortcut (Ctrl+Shift+Space, fallback Alt+Space).
// Uses the shared ActivityLine, keyboard-first action list, Esc to dismiss.

import React, { useEffect, useMemo, useRef, useState } from 'react';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import {
  CalendarClock,
  Camera,
  ClipboardPaste,
  History,
  MessageSquare,
  Mic,
  Search,
  Settings,
  Square,
  Users,
} from 'lucide-react';
import { ActivityLine } from '../../components/ActivityLine';
import { Kbd } from '../../components/ui';
import { useExecutionStore } from '../../stores/executionStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { isTauri, safeInvoke } from '../../services/tauriBridge';

interface SummonAction {
  id: string;
  label: string;
  shortcut?: string;
  icon: React.ReactNode;
  run: () => void | Promise<void>;
}

async function dismissSummonWindow() {
  if (isTauri()) {
    try {
      await getCurrentWebviewWindow().hide();
    } catch {
      // ignore if window already hidden
    }
  }
}

async function openMainTab(tab: string) {
  await dismissSummonWindow();
  await safeInvoke('show_main_window', { tab }).catch(() => {
    window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: tab }));
  });
}

export const SummonWindow: React.FC = () => {
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const voiceState = useVoiceStore((s) => s.state);
  const startDictation = useVoiceStore((s) => s.startDictation);
  const startAssistant = useVoiceStore((s) => s.startAssistant);
  const stopDictation = useVoiceStore((s) => s.stopDictation);
  const startExecution = useExecutionStore((s) => s.startExecution);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);

  const actions = useMemo<SummonAction[]>(
    () => [
      {
        id: 'dictate',
        label: voiceState === 'listening' ? 'Stop dictation' : 'Start dictation',
        shortcut: 'F8',
        icon: <Mic className="w-4 h-4 shrink-0" />,
        run: async () => {
          await dismissSummonWindow();
          if (voiceState === 'listening') {
            await stopDictation();
          } else {
            await startDictation('toggle');
          }
        },
      },
      {
        id: 'talk',
        label: 'Talk to Dex',
        shortcut: 'F9',
        icon: <Mic className="w-4 h-4 shrink-0" />,
        run: async () => {
          await dismissSummonWindow();
          await startAssistant();
        },
      },
      {
        id: 'paste-last',
        label: 'Paste last dictation',
        shortcut: 'Ctrl+Alt+V',
        icon: <ClipboardPaste className="w-4 h-4 shrink-0" />,
        run: async () => {
          await dismissSummonWindow();
          await safeInvoke('paste_last_dictation').catch(() => {});
        },
      },
      {
        id: 'capture',
        label: 'Capture screen',
        icon: <Camera className="w-4 h-4 shrink-0" />,
        run: () => openMainTab('capture'),
      },
      {
        id: 'meetings',
        label: 'Meetings',
        icon: <Users className="w-4 h-4 shrink-0" />,
        run: () => openMainTab('meetings'),
      },
      {
        id: 'stop-all',
        label: 'Emergency stop',
        shortcut: 'Ctrl+Shift+K',
        icon: <Square className="w-4 h-4 shrink-0" />,
        run: async () => {
          await cancelExecution();
          await safeInvoke('kill_switch_stop').catch(() => {});
        },
      },
      {
        id: 'open-chat',
        label: 'Open Chat',
        icon: <MessageSquare className="w-4 h-4 shrink-0" />,
        run: () => openMainTab('assistant'),
      },
      {
        id: 'open-automations',
        label: 'Open Automations',
        icon: <CalendarClock className="w-4 h-4 shrink-0" />,
        run: () => openMainTab('automations'),
      },
      {
        id: 'open-history',
        label: 'Open History',
        icon: <History className="w-4 h-4 shrink-0" />,
        run: () => openMainTab('activity'),
      },
      {
        id: 'open-settings',
        label: 'Open Settings',
        icon: <Settings className="w-4 h-4 shrink-0" />,
        run: () => openMainTab('settings'),
      },
    ],
    [voiceState, stopDictation, startDictation, startAssistant, cancelExecution]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return actions;
    return actions.filter((a) => a.label.toLowerCase().includes(q));
  }, [actions, query]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  useEffect(() => {
    inputRef.current?.focus();
    const onBlur = () => {
      if (isTauri()) void dismissSummonWindow();
    };
    window.addEventListener('blur', onBlur);
    return () => window.removeEventListener('blur', onBlur);
  }, []);

  const executeItem = (index: number) => {
    const item = filtered[index];
    if (item) {
      void item.run();
      return;
    }
    const q = query.trim();
    if (q) {
      setQuery('');
      void dismissSummonWindow();
      void startExecution(q);
      void openMainTab('assistant');
    }
  };

  return (
    <div className="w-screen h-screen bg-[var(--bg-surface)] text-[var(--text-primary)] border border-[var(--border-subtle)] flex flex-col overflow-hidden select-none">
      {/* Input row */}
      <div className="flex items-center gap-2 px-3 h-12 shrink-0">
        <Search className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
        <input
          ref={inputRef}
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'ArrowDown') {
              e.preventDefault();
              setSelectedIndex((i) => Math.min(Math.max(filtered.length - 1, 0), i + 1));
            } else if (e.key === 'ArrowUp') {
              e.preventDefault();
              setSelectedIndex((i) => Math.max(0, i - 1));
            } else if (e.key === 'Enter') {
              e.preventDefault();
              executeItem(selectedIndex);
            } else if (e.key === 'Escape') {
              e.preventDefault();
              void dismissSummonWindow();
            }
          }}
          placeholder="Ask Dex or run an action..."
          aria-label="Ask Dex or run an action"
          className="flex-1 bg-transparent border-0 outline-none text-[14px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
        />
        <Kbd>Esc</Kbd>
      </div>

      {/* Shared signature Activity Line */}
      <ActivityLine surface="summon" className="shrink-0" />

      {/* Action list */}
      <div role="listbox" aria-label="Actions" className="flex-1 overflow-y-auto py-1">
        {filtered.length === 0 ? (
          <button
            type="button"
            onClick={() => executeItem(0)}
            className="w-full flex items-center justify-between gap-3 px-3 h-9 text-left text-[14px] bg-[var(--bg-elevated)] text-[var(--text-primary)] cursor-pointer"
          >
            <span className="truncate">Run in Chat: &ldquo;{query.trim()}&rdquo;</span>
            <Kbd>Enter</Kbd>
          </button>
        ) : (
          filtered.map((item, idx) => {
            const selected = idx === selectedIndex;
            return (
              <button
                key={item.id}
                type="button"
                role="option"
                aria-selected={selected}
                onMouseEnter={() => setSelectedIndex(idx)}
                onClick={() => executeItem(idx)}
                className={`w-full flex items-center justify-between gap-3 px-3 h-9 text-left text-[14px] transition-colors duration-[var(--duration-fast)] cursor-pointer ${
                  selected
                    ? 'bg-[var(--accent-soft)] text-[var(--text-primary)]'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'
                }`}
              >
                <span className="flex items-center gap-2.5 min-w-0">
                  <span className="text-[var(--text-muted)]">{item.icon}</span>
                  <span className="truncate">{item.label}</span>
                </span>
                {item.shortcut && <Kbd>{item.shortcut}</Kbd>}
              </button>
            );
          })
        )}
      </div>
    </div>
  );
};
