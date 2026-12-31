// Main Window Shell
// 4-item sidebar + single header containing the shared ActivityLine and Summon bar trigger.

import React, { useState, useEffect, Suspense, lazy, useCallback } from 'react';
import { Sidebar } from './Sidebar';
import { normalizeTab, resolveInitialTab, TabType } from './tabUtils';
import { ChatView } from '../features/chat/ChatView';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { CommandPalette } from '../components/CommandPalette';
import { ActivityLine } from '../components/ActivityLine';
import { Button, ToastContainer } from '../components/ui';
import { useChatStore } from '../stores/chatStore';
import { useOnboardingStore } from '../stores/onboardingStore';
import { useThemeStore } from '../stores/themeStore';
import { ApprovalModal } from '../features/chat/ApprovalModal';
import { isDevMockMode, safeListen, safeInvoke } from '../services/tauriBridge';
import { Loader2, Mic, MicOff, Search } from 'lucide-react';

const ExecutionGraph = lazy(() =>
  import('../features/graph/ExecutionGraph').then((m) => ({ default: m.ExecutionGraph }))
);
const UnifiedHistoryView = lazy(() =>
  import('../features/history/UnifiedHistoryView').then((m) => ({
    default: m.UnifiedHistoryView,
  }))
);
const ConversationsView = lazy(() =>
  import('../features/conversations/ConversationsView').then((m) => ({
    default: m.ConversationsView,
  }))
);
const AgentMonitorView = lazy(() =>
  import('../features/agents/AgentMonitorView').then((m) => ({ default: m.AgentMonitorView }))
);
const ContextInspectorView = lazy(() =>
  import('../features/context/ContextInspectorView').then((m) => ({
    default: m.ContextInspectorView,
  }))
);
const MemoryView = lazy(() =>
  import('../features/memory/MemoryView').then((m) => ({ default: m.MemoryView }))
);
const SchedulerView = lazy(() =>
  import('../features/scheduler/SchedulerView').then((m) => ({ default: m.SchedulerView }))
);
const AttentionDiagnostics = lazy(() =>
  import('../features/attention/AttentionDiagnostics').then((m) => ({
    default: m.AttentionDiagnostics,
  }))
);
const SettingsView = lazy(() =>
  import('../features/settings/SettingsView').then((m) => ({ default: m.SettingsView }))
);
const SkillsView = lazy(() =>
  import('../features/skills/SkillsView').then((m) => ({ default: m.SkillsView }))
);
const VoiceView = lazy(() =>
  import('../features/voice/VoiceView').then((m) => ({ default: m.VoiceView }))
);
const CaptureView = lazy(() =>
  import('../features/capture/CaptureView').then((m) => ({ default: m.CaptureView }))
);
const MeetingsView = lazy(() =>
  import('../features/meetings/MeetingsView').then((m) => ({ default: m.MeetingsView }))
);
const OnboardingWizard = lazy(() =>
  import('../features/onboarding/OnboardingWizard').then((m) => ({ default: m.OnboardingWizard }))
);

const ViewLoadingFallback: React.FC = () => (
  <div className="flex h-full w-full items-center justify-center bg-[var(--bg-app)]">
    <Loader2 className="w-5 h-5 text-[var(--accent)] animate-spin" />
  </div>
);

export const AppLayout: React.FC = () => {
  const [activeTab, setActiveTab] = useState<TabType>(() =>
    typeof window !== 'undefined' ? resolveInitialTab(window.location.search) : 'assistant'
  );
  const [settingsSection, setSettingsSection] = useState<string>('general');
  const [paletteOpen, setPaletteOpen] = useState<boolean>(false);
  const [wakeStatus, setWakeStatus] = useState<{ enabled: boolean; muted: boolean }>({
    enabled: false,
    muted: false,
  });

  const initThemeListener = useThemeStore((s) => s.initThemeListener);
  const setSidebarCollapsed = useThemeStore((s) => s.setSidebarCollapsed);
  useEffect(() => initThemeListener(), [initThemeListener]);

  useEffect(() => {
    const handleResize = () => {
      if (window.innerWidth < 1024) {
        setSidebarCollapsed(true);
      }
    };
    handleResize();
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  }, [setSidebarCollapsed]);

  useEffect(() => {
    void safeInvoke<{ enabled?: boolean; muted?: boolean }>('get_wake_word_status')
      .then((s) =>
        setWakeStatus({
          enabled: Boolean(s?.enabled ?? true),
          muted: Boolean(s?.muted ?? false),
        })
      )
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void safeListen<boolean>('voice:wake-mute-toggled', (ev) => {
      setWakeStatus((prev) => ({ ...prev, muted: Boolean(ev.payload) }));
    })
      .then((fn) => {
        unlisten = fn;
        if (cancelled) fn();
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && !e.shiftKey) {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const setApprovalDialog = useChatStore((s) => s.setApprovalDialog);
  const { status: onboardingStatus, error: onboardingError, fetchStatus: refetchOnboarding } =
    useOnboardingStore();

  useEffect(() => {
    let cancelled = false;
    const syncPending = () => {
      void safeInvoke<
        Array<{
          request_id: string;
          execution_id: string;
          step_id: string;
          tool_name: string;
          target: string;
          action_summary: string;
        }>
      >('get_pending_approvals')
        .then((list) => {
          if (cancelled) return;
          const items = Array.isArray(list) ? list : [];
          if (items.length > 0 && !useChatStore.getState().approvalDialog?.isOpen) {
            const first = items[0];
            setApprovalDialog({
              isOpen: true,
              executionId: first.execution_id,
              stepId: first.step_id,
              toolName: first.tool_name,
              description: first.action_summary || `Approve ${first.tool_name} on ${first.target}`,
              argsJson: JSON.stringify(
                { target: first.target, request_id: first.request_id },
                null,
                2
              ),
            });
          }
        })
        .catch(() => {});
    };
    syncPending();
    const timer = window.setInterval(syncPending, 5000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [setApprovalDialog]);

  useEffect(() => {
    const handleNavigate = (e: Event) => {
      const customEvent = e as CustomEvent<unknown>;
      const next = normalizeTab(customEvent.detail);
      if (next) setActiveTab(next);
    };
    window.addEventListener('dex:navigate-tab', handleNavigate);

    let unlistenIpc: (() => void) | undefined;
    let cancelled = false;
    void safeListen<unknown>('dex:navigate-tab', (ev) => {
      const next = normalizeTab(ev.payload);
      if (next) setActiveTab(next);
    })
      .then((fn) => {
        unlistenIpc = fn;
        if (cancelled) fn();
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      window.removeEventListener('dex:navigate-tab', handleNavigate);
      if (unlistenIpc) unlistenIpc();
    };
  }, []);

  const handleNavigate = useCallback((tab: TabType, section?: string) => {
    if (section) setSettingsSection(section);
    setActiveTab(tab);
  }, []);

  const wakeLabel = !wakeStatus.enabled
    ? 'Mic off'
    : wakeStatus.muted
      ? 'Muted'
      : 'Listening ready';

  return (
    <div className="flex h-screen w-screen bg-[var(--bg-app)] text-[var(--text-primary)] overflow-hidden relative">
      {!onboardingStatus.is_completed && (
        <Suspense fallback={null}>
          <OnboardingWizard />
        </Suspense>
      )}

      {onboardingStatus.is_completed && onboardingError && (
        <div
          role="alert"
          className="absolute top-0 left-0 right-0 z-40 flex items-center justify-center gap-3 bg-[var(--error-soft)] border-b border-[var(--error-border)] px-3 py-1.5 text-[12px] text-[var(--error)]"
        >
          <span>Setup check failed: {onboardingError}</span>
          <Button size="sm" variant="secondary" onClick={() => void refetchOnboarding()}>
            Retry
          </Button>
        </div>
      )}

      <Sidebar
        activeTab={activeTab}
        setActiveTab={setActiveTab}
        onOpenSettingsSection={setSettingsSection}
      />

      <div className="flex-1 flex flex-col h-full min-w-0 overflow-hidden">
        {isDevMockMode() && (
          <div
            role="alert"
            className="bg-[var(--warning-soft)] border-b border-[var(--warning-border)] text-[var(--warning)] px-3 py-1 text-[12px] text-center shrink-0"
          >
            Dev mock mode — simulated data only.
          </div>
        )}

        {/* Header with shared signature ActivityLine */}
        <header className="h-10 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 flex items-center justify-between gap-3 select-none shrink-0">
          <div className="flex-1 min-w-0">
            <ActivityLine
              surface="header"
              onOpenApproval={() => setActiveTab('assistant')}
            />
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => {
                void safeInvoke<boolean>('toggle_wake_word_mute')
                  .then((m) => setWakeStatus((prev) => ({ ...prev, muted: Boolean(m) })))
                  .catch(() => {});
              }}
              title={`${wakeLabel} (Ctrl+Shift+M)`}
              aria-label={wakeLabel}
              className="flex items-center gap-1.5 h-7 px-2 rounded-[4px] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[12px] text-[var(--text-secondary)] cursor-pointer transition-colors duration-[var(--duration-fast)]"
            >
              {wakeStatus.muted || !wakeStatus.enabled ? (
                <MicOff className="w-3.5 h-3.5" />
              ) : (
                <Mic className="w-3.5 h-3.5 text-[var(--state-ok)]" />
              )}
              <span className="hidden md:inline">{wakeLabel}</span>
            </button>

            <button
              type="button"
              onClick={() => setPaletteOpen(true)}
              title="Summon Dex (Ctrl+K)"
              aria-label="Summon Dex"
              className="flex items-center gap-1.5 h-7 px-2 rounded-[4px] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[12px] text-[var(--text-secondary)] cursor-pointer transition-colors duration-[var(--duration-fast)]"
            >
              <Search className="w-3.5 h-3.5 text-[var(--text-muted)]" />
              <span className="hidden sm:inline">Actions</span>
              <span className="text-[12px] font-mono text-[var(--text-muted)] pl-1">Ctrl+K</span>
            </button>
          </div>
        </header>

        <main className="flex-1 overflow-hidden relative bg-[var(--bg-app)]">
          <ErrorBoundary fallbackTitle="View error">
            <Suspense fallback={<ViewLoadingFallback />}>
              {activeTab === 'assistant' ? (
                <ChatView />
              ) : activeTab === 'conversations' ? (
                <ConversationsView onOpenConversation={() => setActiveTab('assistant')} />
              ) : activeTab === 'automations' ? (
                <SchedulerView />
              ) : activeTab === 'memory' ? (
                <MemoryView />
              ) : activeTab === 'voice' ? (
                <VoiceView />
              ) : activeTab === 'capture' ? (
                <CaptureView />
              ) : activeTab === 'meetings' ? (
                <MeetingsView />
              ) : activeTab === 'skills' ? (
                <SkillsView />
              ) : activeTab === 'activity' ? (
                <UnifiedHistoryView
                  onOpenChat={() => setActiveTab('assistant')}
                  onOpenMeetings={() => setActiveTab('meetings')}
                />
              ) : activeTab === 'graph' ? (
                <ExecutionGraph />
              ) : activeTab === 'context' ? (
                <ContextInspectorView />
              ) : activeTab === 'agents' ? (
                <AgentMonitorView />
              ) : activeTab === 'diagnostics' ? (
                <AttentionDiagnostics />
              ) : (
                <SettingsView initialSection={settingsSection} />
              )}
            </Suspense>
          </ErrorBoundary>
        </main>
      </div>

      <ApprovalModal />
      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onNavigate={handleNavigate}
        onOpenSettingsSection={setSettingsSection}
      />
      <ToastContainer />
    </div>
  );
};
