// Summon Bar / Command Palette (Ctrl+K)
// Keyboard-first launcher inspired by Raycast: immediate input focus,
// embedded shared ActivityLine, flat action list with right-aligned shortcuts, Esc to dismiss.

import React, { useEffect, useMemo, useRef, useState } from 'react';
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
import { Dialog, Kbd } from './ui';
import { ActivityLine } from './ActivityLine';
import { TabType } from '../layout/tabUtils';
import { useChatStore } from '../stores/chatStore';
import { useVoiceStore } from '../stores/voiceStore';
import { useExecutionStore } from '../stores/executionStore';
import { safeInvoke } from '../services/tauriBridge';

export interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  onNavigate: (tab: TabType) => void;
  onOpenSettingsSection?: (section: string) => void;
}

interface SummonAction {
  id: string;
  label: string;
  group: string;
  shortcut?: string;
  icon: React.ReactNode;
  run: () => void | Promise<void>;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  onClose,
  onNavigate,
  onOpenSettingsSection,
}) => {
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const startNewChat = useChatStore((s) => s.startNewChat);
  const startDictation = useVoiceStore((s) => s.startDictation);
  const startAssistant = useVoiceStore((s) => s.startAssistant);
  const stopDictation = useVoiceStore((s) => s.stopDictation);
  const voiceState = useVoiceStore((s) => s.state);
  const startExecution = useExecutionStore((s) => s.startExecution);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);

  const actions = useMemo<SummonAction[]>(
    () => [
      {
        id: 'dictate',
        label: voiceState === 'listening' ? 'Stop dictation' : 'Start dictation',
        group: 'Actions',
        shortcut: 'F8',
        icon: <Mic className="w-4 h-4 shrink-0" />,
        run: () => {
          if (voiceState === 'listening') {
            void stopDictation();
          } else {
            void startDictation('toggle');
          }
        },
      },
      {
        id: 'voice-assistant',
        label: 'Talk to Dex',
        group: 'Actions',
        shortcut: 'F9',
        icon: <Mic className="w-4 h-4 shrink-0" />,
        run: () => {
          void startAssistant();
        },
      },
      {
        id: 'paste-last',
        label: 'Paste last dictation',
        group: 'Actions',
        shortcut: 'Ctrl+Shift+V',
        icon: <ClipboardPaste className="w-4 h-4 shrink-0" />,
        run: () => {
          void safeInvoke('paste_last_dictation').catch(() => {});
        },
      },
      {
        id: 'new-chat',
        label: 'New chat',
        group: 'Actions',
        icon: <MessageSquare className="w-4 h-4 shrink-0" />,
        run: () => {
          startNewChat();
          onNavigate('assistant');
        },
      },
      {
        id: 'capture',
        label: 'Capture screen',
        group: 'Actions',
        icon: <Camera className="w-4 h-4 shrink-0" />,
        run: () => onNavigate('capture'),
      },
      {
        id: 'meetings',
        label: 'Meetings',
        group: 'Actions',
        icon: <Users className="w-4 h-4 shrink-0" />,
        run: () => onNavigate('meetings'),
      },
      {
        id: 'stop-all',
        label: 'Emergency stop',
        group: 'Actions',
        shortcut: 'Ctrl+Shift+K',
        icon: <Square className="w-4 h-4 shrink-0" />,
        run: () => {
          void cancelExecution();
          void safeInvoke('kill_switch_stop').catch(() => {});
        },
      },
      {
        id: 'nav-chat',
        label: 'Open Chat',
        group: 'Navigate',
        icon: <MessageSquare className="w-4 h-4 shrink-0" />,
        run: () => onNavigate('assistant'),
      },
      {
        id: 'nav-automations',
        label: 'Open Automations',
        group: 'Navigate',
        icon: <CalendarClock className="w-4 h-4 shrink-0" />,
        run: () => onNavigate('automations'),
      },
      {
        id: 'nav-history',
        label: 'Open History',
        group: 'Navigate',
        icon: <History className="w-4 h-4 shrink-0" />,
        run: () => onNavigate('activity'),
      },
      {
        id: 'nav-settings',
        label: 'Open Settings',
        group: 'Navigate',
        icon: <Settings className="w-4 h-4 shrink-0" />,
        run: () => {
          onNavigate('settings');
          if (onOpenSettingsSection) onOpenSettingsSection('general');
        },
      },
    ],
    [
      voiceState,
      stopDictation,
      startDictation,
      startAssistant,
      startNewChat,
      cancelExecution,
      onNavigate,
      onOpenSettingsSection,
    ]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return actions;
    return actions.filter(
      (a) => a.label.toLowerCase().includes(q) || a.group.toLowerCase().includes(q)
    );
  }, [actions, query]);

  useEffect(() => {
    if (open) {
      setQuery('');
      setSelectedIndex(0);
      window.setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  const executeItem = (index: number) => {
    const item = filtered[index];
    if (item) {
      onClose();
      void item.run();
      return;
    }
    const q = query.trim();
    if (q) {
      onClose();
      onNavigate('assistant');
      void startExecution(q);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      titleId="summon-bar-title"
      lightDismiss
      className="w-full max-w-[600px] !p-0 overflow-hidden"
    >
      <div className="flex flex-col">
        <h2 id="summon-bar-title" className="sr-only">
          Summon Dex
        </h2>

        {/* Input row */}
        <div className="flex items-center gap-2 px-3 h-11">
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
                onClose();
              }
            }}
            placeholder="Ask Dex or run an action..."
            aria-label="Ask Dex or run an action"
            className="flex-1 bg-transparent border-0 outline-none text-[14px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
          />
          <Kbd>Esc</Kbd>
        </div>

        {/* Shared signature Activity Line */}
        <ActivityLine surface="summon" />

        {/* Filtered action list */}
        <div role="listbox" aria-label="Actions" className="max-h-[320px] overflow-y-auto py-1">
          {filtered.length === 0 ? (
            <button
              type="button"
              onClick={() => executeItem(0)}
              className="w-full flex items-center justify-between gap-3 px-3 h-9 text-left text-[14px] bg-[var(--bg-elevated)] text-[var(--text-primary)] cursor-pointer"
            >
              <span className="truncate">Run in Chat: "{query.trim()}"</span>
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
    </Dialog>
  );
};
