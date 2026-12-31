// Assistant-First Collapsible Sidebar Navigation

import React, { useEffect, useState } from 'react';
import {
  Activity,
  Bot,
  CalendarClock,
  Camera,
  Cat,
  ChevronDown,
  ChevronRight,
  Compass,
  Database,
  LayoutPanelLeft,
  MessageSquare,
  MessagesSquare,
  Mic,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  Pin,
  Plus,
  Settings,
  Sparkles,
  Users,
  Zap,
} from 'lucide-react';
import { TabType } from './tabUtils';
import { useThemeStore } from '../stores/themeStore';
import { useConversationStore } from '../stores/conversationStore';
import { useChatStore } from '../stores/chatStore';
import { useExecutionStore } from '../stores/executionStore';
import { useVoiceStore } from '../stores/voiceStore';
import { usePetStore } from '../stores/petStore';
import { PetCanvas } from '../features/pet/PetCanvas';

interface SidebarProps {
  activeTab: TabType;
  setActiveTab: (tab: TabType) => void;
  onOpenSettingsSection?: (section: string) => void;
}

interface NavItemDef {
  id: TabType;
  label: string;
  icon: React.ReactNode;
}

const PRIMARY_NAV: NavItemDef[] = [
  { id: 'assistant', label: 'Assistant', icon: <Sparkles className="w-4 h-4 shrink-0" /> },
  { id: 'conversations', label: 'Conversations', icon: <MessagesSquare className="w-4 h-4 shrink-0" /> },
  { id: 'automations', label: 'Automations', icon: <CalendarClock className="w-4 h-4 shrink-0" /> },
  { id: 'memory', label: 'Memory', icon: <Database className="w-4 h-4 shrink-0" /> },
  { id: 'voice', label: 'Voice & Dictation', icon: <Mic className="w-4 h-4 shrink-0" /> },
];

const CAPABILITY_NAV: NavItemDef[] = [
  { id: 'capture', label: 'Capture & Annotate', icon: <Camera className="w-4 h-4 shrink-0" /> },
  { id: 'meetings', label: 'Meetings', icon: <Users className="w-4 h-4 shrink-0" /> },
  { id: 'skills', label: 'Skills', icon: <Zap className="w-4 h-4 shrink-0" /> },
  { id: 'activity', label: 'Activity', icon: <Activity className="w-4 h-4 shrink-0" /> },
];

const ADVANCED_NAV: NavItemDef[] = [
  { id: 'graph', label: 'Execution Graph', icon: <Network className="w-4 h-4 shrink-0" /> },
  { id: 'context', label: 'Context Inspector', icon: <Compass className="w-4 h-4 shrink-0" /> },
  { id: 'agents', label: 'Coding Agents', icon: <Bot className="w-4 h-4 shrink-0" /> },
  { id: 'diagnostics', label: 'Diagnostics', icon: <LayoutPanelLeft className="w-4 h-4 shrink-0" /> },
];

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  setActiveTab,
  onOpenSettingsSection,
}) => {
  const collapsed = useThemeStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useThemeStore((s) => s.toggleSidebar);

  const conversations = useConversationStore((s) => s.conversations);
  const activeConversationId = useConversationStore((s) => s.activeConversationId);
  const fetchConversations = useConversationStore((s) => s.fetchConversations);
  const openConversation = useChatStore((s) => s.openConversation);
  const startNewChat = useChatStore((s) => s.startNewChat);

  const isExecuting = useExecutionStore((s) => s.isExecuting);
  const execError = useExecutionStore((s) => s.error);
  const voiceError = useVoiceStore((s) => s.error);
  const mood = usePetStore((s) => s.mood);

  const isAdvancedActive = ADVANCED_NAV.some((item) => item.id === activeTab);
  const [advancedOpen, setAdvancedOpen] = useState(isAdvancedActive);

  useEffect(() => {
    void fetchConversations(false);
  }, [fetchConversations]);

  useEffect(() => {
    if (isAdvancedActive) setAdvancedOpen(true);
  }, [isAdvancedActive]);

  const handleNewChat = () => {
    startNewChat();
    setActiveTab('assistant');
  };

  const handleSelectConversation = async (id: string) => {
    await openConversation(id);
    setActiveTab('assistant');
  };

  const recentConversations = conversations.filter((c) => !c.archived).slice(0, 5);
  const hasAttention = Boolean(execError || voiceError);

  const renderNavButton = (item: NavItemDef) => {
    const active = activeTab === item.id;
    return (
      <button
        key={item.id}
        type="button"
        onClick={() => setActiveTab(item.id)}
        title={collapsed ? item.label : undefined}
        aria-label={item.label}
        aria-current={active ? 'page' : undefined}
        className={`flex items-center ${
          collapsed ? 'w-10 mx-auto justify-center px-0' : 'w-full gap-2.5 px-2.5'
        } h-9 rounded-[var(--radius-md)] text-[13px] font-medium transition-colors duration-[var(--duration-fast)] cursor-pointer ${
          active
            ? 'bg-[var(--accent-soft)] text-[var(--accent)] border border-[var(--accent-border)]'
            : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] border border-transparent'
        }`}
      >
        {item.icon}
        {!collapsed && <span className="truncate">{item.label}</span>}
      </button>
    );
  };

  return (
    <aside
      aria-label="Primary navigation"
      className={`${
        collapsed ? 'w-[64px]' : 'w-[240px]'
      } shrink-0 bg-[var(--bg-sidebar)] border-r border-[var(--border-subtle)] flex flex-col justify-between transition-[width] duration-[var(--duration-normal)] ease-[var(--ease-standard)] select-none h-full overflow-hidden`}
    >
      {/* Top Branding + New Chat + Collapse */}
      <div className="p-3 space-y-3 flex-1 overflow-y-auto overflow-x-hidden">
        <div className={`flex items-center ${collapsed ? 'justify-center' : 'justify-between px-1'}`}>
          {!collapsed && (
            <button
              type="button"
              onClick={() => setActiveTab('assistant')}
              className="flex items-center gap-2 text-left cursor-pointer rounded-[var(--radius-sm)] py-0.5"
            >
              <span className="w-7 h-7 rounded-[var(--radius-md)] bg-[var(--accent-soft)] border border-[var(--accent-border)] flex items-center justify-center text-[var(--accent)]">
                <Sparkles className="w-4 h-4" />
              </span>
              <span className="text-sm font-semibold tracking-tight text-[var(--text-primary)]">
                Dex
              </span>
            </button>
          )}
          <button
            type="button"
            onClick={toggleSidebar}
            title={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            aria-expanded={!collapsed}
            className="w-8 h-8 rounded-[var(--radius-md)] flex items-center justify-center text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
          >
            {collapsed ? <PanelLeftOpen className="w-4 h-4" /> : <PanelLeftClose className="w-4 h-4" />}
          </button>
        </div>

        {/* Prominent New Chat */}
        <button
          type="button"
          onClick={handleNewChat}
          title={collapsed ? 'New chat' : undefined}
          aria-label="New chat"
          className={`flex items-center ${
            collapsed ? 'w-10 mx-auto justify-center px-0' : 'w-full justify-center gap-2 px-3'
          } h-9 rounded-[var(--radius-md)] bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[var(--accent-fg)] text-[13px] font-medium shadow-[var(--shadow-sm)] transition-colors cursor-pointer`}
        >
          <Plus className="w-4 h-4 shrink-0" />
          {!collapsed && <span>New Chat</span>}
        </button>

        {/* Primary Navigation */}
        <nav aria-label="Main sections" className="space-y-0.5 pt-1">
          {PRIMARY_NAV.map(renderNavButton)}
        </nav>

        {/* Additional Capabilities */}
        <div className="pt-2 border-t border-[var(--border-subtle)] space-y-0.5">
          {!collapsed && (
            <div className="px-2.5 pb-1 text-[11px] font-medium text-[var(--text-muted)]">
              Capabilities
            </div>
          )}
          {CAPABILITY_NAV.map(renderNavButton)}
        </div>

        {/* Recent Conversations (only when real persisted data exists) */}
        {!collapsed && recentConversations.length > 0 && (
          <div className="pt-2 border-t border-[var(--border-subtle)] space-y-0.5">
            <div className="px-2.5 pb-1 flex items-center justify-between">
              <span className="text-[11px] font-medium text-[var(--text-muted)]">Recent</span>
              <button
                type="button"
                onClick={() => setActiveTab('conversations')}
                className="text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                All
              </button>
            </div>
            {recentConversations.map((conv) => {
              const isCurrent = activeTab === 'assistant' && activeConversationId === conv.id;
              return (
                <button
                  key={conv.id}
                  type="button"
                  onClick={() => void handleSelectConversation(conv.id)}
                  className={`w-full flex items-center gap-2 px-2.5 h-8 rounded-[var(--radius-sm)] text-xs text-left transition-colors cursor-pointer ${
                    isCurrent
                      ? 'bg-[var(--bg-hover)] text-[var(--text-primary)] font-medium'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]/60'
                  }`}
                  title={conv.title}
                >
                  {conv.pinned ? (
                    <Pin className="w-3 h-3 text-[var(--accent)] shrink-0" />
                  ) : (
                    <MessageSquare className="w-3 h-3 text-[var(--text-muted)] shrink-0" />
                  )}
                  <span className="truncate flex-1">{conv.title}</span>
                </button>
              );
            })}
          </div>
        )}

        {/* Collapsible Advanced Section */}
        <div className="pt-2 border-t border-[var(--border-subtle)]">
          {collapsed ? (
            <div className="space-y-0.5">{ADVANCED_NAV.map(renderNavButton)}</div>
          ) : (
            <>
              <button
                type="button"
                onClick={() => setAdvancedOpen((v) => !v)}
                aria-expanded={advancedOpen}
                className="w-full flex items-center justify-between px-2.5 py-1.5 text-[11px] font-medium text-[var(--text-muted)] hover:text-[var(--text-secondary)] cursor-pointer rounded-[var(--radius-sm)]"
              >
                <span>Advanced</span>
                {advancedOpen ? (
                  <ChevronDown className="w-3.5 h-3.5" />
                ) : (
                  <ChevronRight className="w-3.5 h-3.5" />
                )}
              </button>
              {advancedOpen && (
                <div className="space-y-0.5 mt-0.5">{ADVANCED_NAV.map(renderNavButton)}</div>
              )}
            </>
          )}
        </div>
      </div>

      {/* Bottom Section: Companion Access, Settings & Compact Status */}
      <div className="p-3 border-t border-[var(--border-subtle)] space-y-1.5 bg-[var(--bg-sidebar)]">
        {/* Compact Cyber Cat Companion Access */}
        <button
          type="button"
          onClick={() => {
            if (onOpenSettingsSection) {
              onOpenSettingsSection('companion');
            }
            setActiveTab('settings');
          }}
          title={collapsed ? 'Cyber Cat Companion' : 'Open companion preferences'}
          aria-label="Cyber Cat Companion"
          className={`flex items-center ${
            collapsed ? 'w-10 mx-auto justify-center px-0' : 'w-full gap-2.5 px-2.5'
          } h-9 rounded-[var(--radius-md)] text-[13px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors cursor-pointer`}
        >
          {collapsed ? (
            <Cat className="w-4 h-4 shrink-0" />
          ) : (
            <>
              <span className="w-6 h-6 rounded-full bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex items-center justify-center overflow-hidden shrink-0">
                <span className="scale-150 flex items-center justify-center">
                  <PetCanvas size={24} mini interactive={false} />
                </span>
              </span>
              <span className="truncate flex-1 text-left">Companion</span>
              <span className="text-[11px] text-[var(--text-muted)] capitalize">{mood}</span>
            </>
          )}
        </button>

        {/* Settings */}
        <button
          type="button"
          onClick={() => setActiveTab('settings')}
          title={collapsed ? 'Settings' : undefined}
          aria-label="Settings"
          aria-current={activeTab === 'settings' ? 'page' : undefined}
          className={`flex items-center ${
            collapsed ? 'w-10 mx-auto justify-center px-0' : 'w-full gap-2.5 px-2.5'
          } h-9 rounded-[var(--radius-md)] text-[13px] font-medium transition-colors cursor-pointer ${
            activeTab === 'settings'
              ? 'bg-[var(--accent-soft)] text-[var(--accent)] border border-[var(--accent-border)]'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] border border-transparent'
          }`}
        >
          <Settings className="w-4 h-4 shrink-0" />
          {!collapsed && <span>Settings</span>}
        </button>

        {/* Compact Status */}
        {!collapsed && (
          <div className="px-2.5 pt-1 flex items-center justify-between text-[11px] text-[var(--text-muted)]">
            <span className="flex items-center gap-1.5">
              <span
                aria-hidden="true"
                className={`w-1.5 h-1.5 rounded-full ${
                  hasAttention
                    ? 'bg-[var(--error)]'
                    : isExecuting
                      ? 'bg-[var(--accent)] animate-pulse'
                      : 'bg-[var(--success)]'
                }`}
              />
              <span>
                {hasAttention ? 'Attention needed' : isExecuting ? 'Working' : 'Ready'}
              </span>
            </span>
            <span className="font-mono text-[10px]">Ctrl+K</span>
          </div>
        )}
      </div>
    </aside>
  );
};
