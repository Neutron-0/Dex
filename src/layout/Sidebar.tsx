// Main Window Sidebar — strictly 4 primary items: Chat, Automations, History, Settings.
// Listening status and Actions (Ctrl+K) live in the sidebar footer so there is
// no empty top header row when idle.

import React from 'react';
import {
  CalendarClock,
  History,
  MessageSquare,
  Mic,
  MicOff,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Search,
  Settings,
} from 'lucide-react';
import { TabType } from './tabUtils';
import { useThemeStore } from '../stores/themeStore';
import { useChatStore } from '../stores/chatStore';
import { useExecutionStore } from '../stores/executionStore';
import { useVoiceStore } from '../stores/voiceStore';
import { StatusDot } from '../components/ui';

interface SidebarProps {
  activeTab: TabType;
  setActiveTab: (tab: TabType) => void;
  onOpenPalette: () => void;
  wakeEnabled: boolean;
  wakeMuted: boolean;
  onToggleWakeMute: () => void;
  onOpenSettingsSection?: (section: string) => void;
}

interface NavItemDef {
  id: TabType;
  label: string;
  matchTabs: TabType[];
  icon: React.ReactNode;
}

const NAV_ITEMS: NavItemDef[] = [
  {
    id: 'assistant',
    label: 'Chat',
    matchTabs: ['assistant'],
    icon: <MessageSquare className="w-4 h-4 shrink-0" />,
  },
  {
    id: 'automations',
    label: 'Automations',
    matchTabs: ['automations'],
    icon: <CalendarClock className="w-4 h-4 shrink-0" />,
  },
  {
    id: 'activity',
    label: 'History',
    matchTabs: ['activity', 'conversations', 'capture', 'meetings'],
    icon: <History className="w-4 h-4 shrink-0" />,
  },
];

const SETTINGS_MATCH: TabType[] = [
  'settings',
  'voice',
  'memory',
  'skills',
  'graph',
  'context',
  'agents',
  'diagnostics',
];

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  setActiveTab,
  onOpenPalette,
  wakeEnabled,
  wakeMuted,
  onToggleWakeMute,
}) => {
  const collapsed = useThemeStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useThemeStore((s) => s.toggleSidebar);
  const startNewChat = useChatStore((s) => s.startNewChat);
  const execError = useExecutionStore((s) => s.error);
  const voiceError = useVoiceStore((s) => s.error);

  const hasAttention = Boolean(execError || voiceError);
  const wakeLabel = !wakeEnabled ? 'Mic off' : wakeMuted ? 'Muted' : 'Listening ready';

  const handleNewChat = () => {
    startNewChat();
    setActiveTab('assistant');
  };

  const renderItem = (
    key: string,
    label: string,
    icon: React.ReactNode,
    active: boolean,
    onClick: () => void,
    options?: { dot?: boolean; rightText?: string; title?: string }
  ) => (
    <button
      key={key}
      type="button"
      onClick={onClick}
      title={options?.title ?? (collapsed ? label : undefined)}
      aria-label={label}
      aria-current={active ? 'page' : undefined}
      className={`flex items-center ${
        collapsed ? 'w-9 mx-auto justify-center px-0' : 'w-full gap-2.5 px-2.5'
      } h-8 rounded-[4px] text-[14px] font-normal transition-colors duration-[var(--duration-fast)] cursor-pointer ${
        active
          ? 'bg-[var(--bg-hover)] text-[var(--text-primary)] font-semibold'
          : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]'
      }`}
    >
      {icon}
      {!collapsed && <span className="truncate flex-1 text-left">{label}</span>}
      {!collapsed && options?.rightText && (
        <span className="text-[12px] font-mono text-[var(--text-muted)] shrink-0">
          {options.rightText}
        </span>
      )}
      {!collapsed && options?.dot && <StatusDot tone="error" />}
    </button>
  );

  return (
    <aside
      aria-label="Primary navigation"
      className={`${
        collapsed ? 'w-[52px]' : 'w-[208px]'
      } shrink-0 bg-[var(--bg-sidebar)] border-r border-[var(--border-subtle)] flex flex-col justify-between transition-[width] duration-[var(--duration-normal)] ease-[var(--ease-standard)] select-none h-full overflow-hidden`}
    >
      <div className="p-2 space-y-1 flex-1 overflow-y-auto overflow-x-hidden">
        {/* Top bar: app name + collapse */}
        <div
          className={`flex items-center h-8 mb-1 ${
            collapsed ? 'justify-center' : 'justify-between px-2'
          }`}
        >
          {!collapsed && (
            <span className="text-[14px] font-semibold text-[var(--text-primary)]">Dex</span>
          )}
          <button
            type="button"
            onClick={toggleSidebar}
            aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            title={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            className="w-7 h-7 flex items-center justify-center rounded-[4px] text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
          >
            {collapsed ? (
              <PanelLeftOpen className="w-4 h-4" />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
        </div>

        {/* New chat */}
        <button
          type="button"
          onClick={handleNewChat}
          title={collapsed ? 'New chat' : undefined}
          aria-label="New chat"
          className={`flex items-center ${
            collapsed ? 'w-9 mx-auto justify-center px-0' : 'w-full gap-2.5 px-2.5'
          } h-8 mb-2 rounded-[4px] border border-[var(--border-strong)] bg-[var(--bg-surface)] hover:bg-[var(--bg-hover)] text-[14px] text-[var(--text-primary)] transition-colors duration-[var(--duration-fast)] cursor-pointer`}
        >
          <Plus className="w-4 h-4 shrink-0" />
          {!collapsed && <span className="truncate">New chat</span>}
        </button>

        {/* Primary 3 items */}
        <nav className="space-y-0.5">
          {NAV_ITEMS.map((item) =>
            renderItem(
              item.id,
              item.label,
              item.icon,
              item.matchTabs.includes(activeTab),
              () => setActiveTab(item.id)
            )
          )}
        </nav>
      </div>

      {/* Footer: listening status, Actions (Ctrl+K), and 4th item (Settings) */}
      <div className="p-2 border-t border-[var(--border-subtle)] space-y-0.5">
        {renderItem(
          'actions',
          'Actions',
          <Search className="w-4 h-4 shrink-0" />,
          false,
          onOpenPalette,
          { rightText: 'Ctrl+K', title: 'Actions (Ctrl+K)' }
        )}
        {renderItem(
          'wake-mute',
          wakeLabel,
          wakeMuted || !wakeEnabled ? (
            <MicOff className="w-4 h-4 shrink-0 text-[var(--text-muted)]" />
          ) : (
            <Mic className="w-4 h-4 shrink-0 text-[var(--state-ok)]" />
          ),
          false,
          onToggleWakeMute,
          { title: `${wakeLabel} (Ctrl+Shift+M)` }
        )}
        {renderItem(
          'settings',
          'Settings',
          <Settings className="w-4 h-4 shrink-0" />,
          SETTINGS_MATCH.includes(activeTab),
          () => setActiveTab('settings'),
          { dot: hasAttention }
        )}
      </div>
    </aside>
  );
};
