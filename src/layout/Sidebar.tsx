// Main Window Sidebar — strictly 4 primary items: Chat, Automations, History, Settings.
// No sparkle/robot icons, no companion pet inside working screens.

import React from 'react';
import {
  CalendarClock,
  History,
  MessageSquare,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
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
    matchTabs: ['assistant', 'conversations'],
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
    matchTabs: ['activity', 'capture', 'meetings', 'voice'],
    icon: <History className="w-4 h-4 shrink-0" />,
  },
];

const SETTINGS_MATCH: TabType[] = [
  'settings',
  'memory',
  'skills',
  'graph',
  'context',
  'agents',
  'diagnostics',
];

export const Sidebar: React.FC<SidebarProps> = ({ activeTab, setActiveTab }) => {
  const collapsed = useThemeStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useThemeStore((s) => s.toggleSidebar);
  const startNewChat = useChatStore((s) => s.startNewChat);
  const execError = useExecutionStore((s) => s.error);
  const voiceError = useVoiceStore((s) => s.error);

  const hasAttention = Boolean(execError || voiceError);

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
    dot?: boolean
  ) => (
    <button
      key={key}
      type="button"
      onClick={onClick}
      title={collapsed ? label : undefined}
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
      {!collapsed && dot && <StatusDot tone="error" />}
    </button>
  );

  return (
    <aside
      aria-label="Primary navigation"
      className={`${
        collapsed ? 'w-[52px]' : 'w-[196px]'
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

      {/* Bottom: 4th item (Settings) */}
      <div className="p-2 border-t border-[var(--border-subtle)]">
        {renderItem(
          'settings',
          'Settings',
          <Settings className="w-4 h-4 shrink-0" />,
          SETTINGS_MATCH.includes(activeTab),
          () => setActiveTab('settings'),
          hasAttention
        )}
      </div>
    </aside>
  );
};
