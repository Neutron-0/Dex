// Application-Level Command Palette (Ctrl+K)
// Fast, keyboard-first navigation across conversations, sections, settings, and actions.

import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Activity,
  Bot,
  CalendarClock,
  Camera,
  Compass,
  Database,
  LayoutPanelLeft,
  MessageSquare,
  MessagesSquare,
  Mic,
  Moon,
  Network,
  PanelLeft,
  Plus,
  Search,
  Settings,
  Sparkles,
  Sun,
  Users,
  Volume2,
  X,
  Zap,
} from 'lucide-react';
import { Dialog, Kbd } from './ui';
import { TabType } from '../layout/tabUtils';
import { useConversationStore } from '../stores/conversationStore';
import { useChatStore } from '../stores/chatStore';
import { useThemeStore } from '../stores/themeStore';
import { useVoiceStore } from '../stores/voiceStore';

interface CommandItem {
  id: string;
  group: 'Actions' | 'Conversations' | 'Navigate' | 'Settings';
  label: string;
  subtitle?: string;
  icon: React.ReactNode;
  shortcut?: string;
  onSelect: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  onNavigate: (tab: TabType, settingsSection?: string) => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  onClose,
  onNavigate,
}) => {
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const conversations = useConversationStore((s) => s.conversations);
  const openConversation = useChatStore((s) => s.openConversation);
  const startNewChat = useChatStore((s) => s.startNewChat);
  const resolvedTheme = useThemeStore((s) => s.resolvedTheme);
  const setThemeMode = useThemeStore((s) => s.setThemeMode);
  const toggleSidebar = useThemeStore((s) => s.toggleSidebar);
  const startDictation = useVoiceStore((s) => s.startDictation);
  const startAssistant = useVoiceStore((s) => s.startAssistant);

  useEffect(() => {
    if (open) {
      setQuery('');
      setSelectedIndex(0);
      window.setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  const items = useMemo<CommandItem[]>(() => {
    const base: CommandItem[] = [
      {
        id: 'action-new-chat',
        group: 'Actions',
        label: 'New chat',
        subtitle: 'Start a fresh conversation with Dex',
        icon: <Plus className="w-4 h-4" />,
        onSelect: () => {
          startNewChat();
          onNavigate('assistant');
        },
      },
      {
        id: 'action-voice-assistant',
        group: 'Actions',
        label: 'Start Voice Assistant',
        subtitle: 'Speak directly to Dex',
        icon: <Volume2 className="w-4 h-4" />,
        shortcut: 'F9',
        onSelect: () => {
          void startAssistant('toggle');
        },
      },
      {
        id: 'action-dictation',
        group: 'Actions',
        label: 'Start Smart Dictation',
        subtitle: 'Transcribe speech into the focused app',
        icon: <Mic className="w-4 h-4" />,
        shortcut: 'F8',
        onSelect: () => {
          void startDictation('toggle');
        },
      },
      {
        id: 'action-toggle-theme',
        group: 'Actions',
        label: resolvedTheme === 'dark' ? 'Switch to Light theme' : 'Switch to Dark theme',
        icon: resolvedTheme === 'dark' ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />,
        onSelect: () => {
          setThemeMode(resolvedTheme === 'dark' ? 'light' : 'dark');
        },
      },
      {
        id: 'action-toggle-sidebar',
        group: 'Actions',
        label: 'Toggle sidebar',
        icon: <PanelLeft className="w-4 h-4" />,
        onSelect: () => toggleSidebar(),
      },
      // Primary navigation
      {
        id: 'nav-assistant',
        group: 'Navigate',
        label: 'Assistant',
        subtitle: 'Home & active conversation',
        icon: <Sparkles className="w-4 h-4" />,
        onSelect: () => onNavigate('assistant'),
      },
      {
        id: 'nav-conversations',
        group: 'Navigate',
        label: 'Conversations',
        subtitle: 'Browse, search, pin, and archive chats',
        icon: <MessagesSquare className="w-4 h-4" />,
        onSelect: () => onNavigate('conversations'),
      },
      {
        id: 'nav-automations',
        group: 'Navigate',
        label: 'Automations',
        subtitle: 'Routines and scheduled tasks',
        icon: <CalendarClock className="w-4 h-4" />,
        onSelect: () => onNavigate('automations'),
      },
      {
        id: 'nav-memory',
        group: 'Navigate',
        label: 'Memory',
        subtitle: 'Personal facts and context Dex remembers',
        icon: <Database className="w-4 h-4" />,
        onSelect: () => onNavigate('memory'),
      },
      {
        id: 'nav-voice',
        group: 'Navigate',
        label: 'Voice & Dictation',
        subtitle: 'Voice assistant, dictation, and dictionary',
        icon: <Mic className="w-4 h-4" />,
        onSelect: () => onNavigate('voice'),
      },
      {
        id: 'nav-capture',
        group: 'Navigate',
        label: 'Capture & Annotate',
        subtitle: 'Screenshots, image editor, OCR, and screen recording',
        icon: <Camera className="w-4 h-4" />,
        onSelect: () => onNavigate('capture'),
      },
      {
        id: 'nav-meetings',
        group: 'Navigate',
        label: 'Meetings & Transcription',
        subtitle: 'Consent-gated meeting recorder and media transcription',
        icon: <Users className="w-4 h-4" />,
        onSelect: () => onNavigate('meetings'),
      },
      {
        id: 'nav-skills',
        group: 'Navigate',
        label: 'Skills',
        subtitle: 'Reusable assistant capabilities',
        icon: <Zap className="w-4 h-4" />,
        onSelect: () => onNavigate('skills'),
      },
      {
        id: 'nav-activity',
        group: 'Navigate',
        label: 'Activity',
        subtitle: 'Recent assistant actions and task runs',
        icon: <Activity className="w-4 h-4" />,
        onSelect: () => onNavigate('activity'),
      },
      {
        id: 'nav-graph',
        group: 'Navigate',
        label: 'Execution Graph (Advanced)',
        icon: <Network className="w-4 h-4" />,
        onSelect: () => onNavigate('graph'),
      },
      {
        id: 'nav-context',
        group: 'Navigate',
        label: 'Context Inspector (Advanced)',
        icon: <Compass className="w-4 h-4" />,
        onSelect: () => onNavigate('context'),
      },
      {
        id: 'nav-agents',
        group: 'Navigate',
        label: 'Coding Agents (Advanced)',
        icon: <Bot className="w-4 h-4" />,
        onSelect: () => onNavigate('agents'),
      },
      {
        id: 'nav-diagnostics',
        group: 'Navigate',
        label: 'Attention Diagnostics (Advanced)',
        icon: <LayoutPanelLeft className="w-4 h-4" />,
        onSelect: () => onNavigate('diagnostics'),
      },
      // Settings categories
      ...[
        ['general', 'General Settings'],
        ['appearance', 'Appearance & Theme Settings'],
        ['assistant', 'Assistant & Model Settings'],
        ['voice', 'Voice & Dictation Settings'],
        ['automations', 'Automations Settings'],
        ['memory', 'Memory Settings'],
        ['privacy', 'Privacy & Permissions'],
        ['companion', 'Cyber Cat Companion Settings'],
        ['advanced', 'Advanced & Diagnostics Settings'],
      ].map(([sec, label]) => ({
        id: `settings-${sec}`,
        group: 'Settings' as const,
        label,
        icon: <Settings className="w-4 h-4" />,
        onSelect: () => onNavigate('settings', sec),
      })),
    ];

    const convItems: CommandItem[] = conversations
      .filter((c) => !c.archived)
      .slice(0, 12)
      .map((c) => ({
        id: `conv-${c.id}`,
        group: 'Conversations',
        label: c.title,
        subtitle: c.preview ?? undefined,
        icon: <MessageSquare className="w-4 h-4" />,
        onSelect: () => {
          void openConversation(c.id).then(() => onNavigate('assistant'));
        },
      }));

    return [...base, ...convItems];
  }, [
    conversations,
    onNavigate,
    openConversation,
    resolvedTheme,
    setThemeMode,
    startAssistant,
    startDictation,
    startNewChat,
    toggleSidebar,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items.slice(0, 14);
    return items
      .filter(
        (i) =>
          i.label.toLowerCase().includes(q) ||
          (i.subtitle && i.subtitle.toLowerCase().includes(q)) ||
          i.group.toLowerCase().includes(q)
      )
      .slice(0, 18);
  }, [items, query]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const activeEl = document.getElementById(`cmd-option-${selectedIndex}`);
    activeEl?.scrollIntoView({ block: 'nearest' });
  }, [open, selectedIndex]);

  const runItem = (item: CommandItem | undefined) => {
    if (!item) return;
    onClose();
    item.onSelect();
  };

  const activeOptionId = filtered.length > 0 ? `cmd-option-${selectedIndex}` : undefined;

  return (
    <Dialog
      open={open}
      onClose={onClose}
      titleId="command-palette-title"
      lightDismiss
      className="w-full max-w-xl p-0 overflow-hidden"
    >
      <h1 id="command-palette-title" className="sr-only">
        Command Palette
      </h1>
      <div className="flex items-center gap-2.5 px-4 py-3 border-b border-[var(--border-subtle)]">
        <Search className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
        <input
          ref={inputRef}
          type="text"
          role="combobox"
          aria-expanded={open}
          aria-controls="command-palette-listbox"
          aria-activedescendant={activeOptionId}
          aria-autocomplete="list"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'ArrowDown') {
              e.preventDefault();
              setSelectedIndex((i) => (filtered.length ? (i + 1) % filtered.length : 0));
            } else if (e.key === 'ArrowUp') {
              e.preventDefault();
              setSelectedIndex((i) =>
                filtered.length ? (i - 1 + filtered.length) % filtered.length : 0
              );
            } else if (e.key === 'Home') {
              e.preventDefault();
              setSelectedIndex(0);
            } else if (e.key === 'End') {
              e.preventDefault();
              setSelectedIndex(Math.max(0, filtered.length - 1));
            } else if (e.key === 'Enter') {
              if (e.nativeEvent.isComposing || e.keyCode === 229) return;
              e.preventDefault();
              runItem(filtered[selectedIndex]);
            }
          }}
          placeholder="Search conversations, settings, or actions…"
          aria-label="Search commands"
          className="flex-1 bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] outline-none focus-visible:shadow-none"
        />
        {query && (
          <button
            type="button"
            onClick={() => {
              setQuery('');
              inputRef.current?.focus();
            }}
            aria-label="Clear search"
            className="p-1 rounded hover:bg-[var(--bg-hover)] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        )}
      </div>

      <div
        id="command-palette-listbox"
        className="max-h-[360px] overflow-y-auto p-2 space-y-0.5"
        role="listbox"
        aria-label="Commands"
      >
        {filtered.length === 0 ? (
          <div className="py-10 text-center text-xs text-[var(--text-muted)]">
            No matching conversations, settings, or actions.
          </div>
        ) : (
          filtered.map((item, idx) => {
            const active = idx === selectedIndex;
            return (
              <div
                key={item.id}
                id={`cmd-option-${idx}`}
                role="option"
                aria-selected={active}
                onMouseEnter={() => setSelectedIndex(idx)}
                onClick={() => runItem(item)}
                className={`w-full flex items-center gap-3 px-3 py-2 rounded-[var(--radius-md)] text-left transition-colors cursor-pointer ${
                  active
                    ? 'bg-[var(--accent-soft)] text-[var(--text-primary)]'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'
                }`}
              >
                <span className={active ? 'text-[var(--accent)]' : 'text-[var(--text-muted)]'}>
                  {item.icon}
                </span>
                <div className="flex-1 min-w-0">
                  <div className="text-[13px] font-medium truncate">{item.label}</div>
                  {item.subtitle && (
                    <div className="text-[11px] text-[var(--text-muted)] truncate">
                      {item.subtitle}
                    </div>
                  )}
                </div>
                <span className="text-[10px] uppercase tracking-wider text-[var(--text-muted)] shrink-0">
                  {item.group}
                </span>
                {item.shortcut && <Kbd>{item.shortcut}</Kbd>}
              </div>
            );
          })
        )}
      </div>

      <div className="px-4 py-2 border-t border-[var(--border-subtle)] bg-[var(--bg-sidebar)] flex items-center justify-between text-[11px] text-[var(--text-muted)]">
        <div className="flex items-center gap-3">
          <span><Kbd>↑↓</Kbd> Navigate</span>
          <span><Kbd>↵</Kbd> Open</span>
        </div>
        <span><Kbd>Esc</Kbd> Close</span>
      </div>
    </Dialog>
  );
};
