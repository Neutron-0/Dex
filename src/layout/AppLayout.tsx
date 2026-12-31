// Application Shell — Assistant-First Workspace Layout

import React, { useState, useEffect, Suspense, lazy, useCallback } from 'react';
import { Sidebar } from './Sidebar';
import { getTabLabel, normalizeTab, resolveInitialTab, TabType } from './tabUtils';
import { ChatView } from '../features/chat/ChatView';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { CommandPalette } from '../components/CommandPalette';
import { ToastContainer } from '../components/ui';
import { useExecutionStore } from '../stores/executionStore';
import { useChatStore } from '../stores/chatStore';
import { useOnboardingStore } from '../stores/onboardingStore';
import { useThemeStore } from '../stores/themeStore';
import { ApprovalModal } from '../features/chat/ApprovalModal';
import { isDevMockMode, safeListen, safeInvoke } from '../services/tauriBridge';
import {
  AlertCircle,
  CheckCircle2,
  Columns,
  Loader2,
  Mic,
  MicOff,
  OctagonAlert,
  Pause,
  Play,
  Search,
  Sparkles,
  Square,
} from 'lucide-react';

const ExecutionGraph = lazy(() =>
  import('../features/graph/ExecutionGraph').then((m) => ({ default: m.ExecutionGraph }))
);
const ActivityTimeline = lazy(() =>
  import('../features/timeline/ActivityTimeline').then((m) => ({ default: m.ActivityTimeline }))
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
    <Loader2 className="w-6 h-6 text-[var(--accent)] animate-spin" />
  </div>
);

function getConversationalStatus(status: string): string {
  switch (status) {
    case 'received':
    case 'understanding':
      return 'Understanding your request…';
    case 'planning':
      return 'Planning next steps…';
    case 'executing':
    case 'observing':
    case 'deciding':
    case 'verifying':
    case 'recovering':
      return 'Working on your task…';
    case 'waiting_approval':
      return 'Waiting for your approval…';
    case 'paused':
      return 'Paused';
    case 'completed':
      return 'Finished';
    case 'failed':
      return 'Stopped with an issue';
    case 'cancelled':
      return 'Cancelled';
    default:
      return 'Working…';
  }
}

export const AppLayout: React.FC = () => {
  const [activeTab, setActiveTab] = useState<TabType>(() =>
    typeof window !== 'undefined' ? resolveInitialTab(window.location.search) : 'assistant'
  );
  const [settingsSection, setSettingsSection] = useState<string>('general');
  // Default chat layout is full-width; split execution graph is an optional advanced toggle.
  const [splitView, setSplitView] = useState<boolean>(false);
  const [paletteOpen, setPaletteOpen] = useState<boolean>(false);
  const [wakeStatus, setWakeStatus] = useState<{ enabled: boolean; muted: boolean }>({
    enabled: false,
    muted: false,
  });

  const initThemeListener = useThemeStore((s) => s.initThemeListener);
  const setSidebarCollapsed = useThemeStore((s) => s.setSidebarCollapsed);
  useEffect(() => initThemeListener(), [initThemeListener]);

  // Auto-collapse sidebar on narrow desktop windows (<1024px) to preserve workspace room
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

  // Global Ctrl+K Command Palette shortcut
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

  const status = useExecutionStore((s) => s.status);
  const isExecuting = useExecutionStore((s) => s.isExecuting);
  const executionError = useExecutionStore((s) => s.error);
  const pauseExecution = useExecutionStore((s) => s.pauseExecution);
  const resumeExecution = useExecutionStore((s) => s.resumeExecution);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);
  const currentGoal = useExecutionStore((s) => s.currentExecution?.goal);
  const approvalOpen = useChatStore((s) => s.approvalDialog?.isOpen ?? false);
  const setApprovalDialog = useChatStore((s) => s.setApprovalDialog);
  const { status: onboardingStatus, error: onboardingError, fetchStatus: refetchOnboarding } =
    useOnboardingStore();
  const [pendingApprovalsCount, setPendingApprovalsCount] = useState(0);

  // Sync any pending approvals from voice/Telegram/background runs on load.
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
          setPendingApprovalsCount(items.length);
          if (items.length > 0 && !useChatStore.getState().approvalDialog?.isOpen) {
            const first = items[0];
            setApprovalDialog({
              isOpen: true,
              executionId: first.execution_id,
              stepId: first.step_id,
              toolName: first.tool_name,
              description: first.action_summary || `Approve ${first.tool_name} on ${first.target}`,
              argsJson: JSON.stringify({ target: first.target, request_id: first.request_id }, null, 2),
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
      .catch((e: unknown) => {
        console.warn('Failed to subscribe to dex:navigate-tab IPC event:', e);
      });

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
    ? 'Wake word off'
    : wakeStatus.muted
      ? 'Wake word muted'
      : 'Wake word ready';

  return (
    <div className="flex h-screen w-screen bg-[var(--bg-app)] text-[var(--text-primary)] overflow-hidden relative">
      {!onboardingStatus.is_completed && (
        <Suspense fallback={null}>
          <OnboardingWizard />
        </Suspense>
      )}

      {onboardingStatus.is_completed && onboardingError && (
        <div className="absolute top-0 left-0 right-0 z-40 flex items-center justify-center gap-3 bg-[var(--error-soft)] border-b border-[var(--error-border)] px-4 py-2 text-xs text-[var(--error)]">
          <span>Could not check first-run setup status: {onboardingError}</span>
          <button
            type="button"
            onClick={() => void refetchOnboarding()}
            className="px-2.5 py-1 rounded-[var(--radius-sm)] bg-[var(--bg-surface)] border border-[var(--error-border)] font-medium cursor-pointer"
          >
            Retry
          </button>
        </div>
      )}

      {/* Left Sidebar */}
      <Sidebar
        activeTab={activeTab}
        setActiveTab={setActiveTab}
        onOpenSettingsSection={setSettingsSection}
      />

      {/* Main Workspace */}
      <div className="flex-1 flex flex-col h-full min-w-0 overflow-hidden">
        {isDevMockMode() && (
          <div
            role="alert"
            className="bg-[var(--warning-soft)] border-b border-[var(--warning-border)] text-[var(--warning)] px-4 py-1.5 text-xs font-semibold text-center shrink-0"
          >
            DEV MOCK MODE — Not connected to Dex desktop backend. All displayed data is simulated and excluded from production builds.
          </div>
        )}
        {/* Clean Top Header */}
        <header className="h-12 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)]/80 backdrop-blur-sm px-4 flex items-center justify-between gap-3 select-none shrink-0">
          <div className="flex items-center gap-3 min-w-0">
            <h1 className="text-[13px] font-semibold text-[var(--text-primary)] truncate">
              {getTabLabel(activeTab)}
            </h1>

            {/* Conversational Active Execution Status */}
            {currentGoal && isExecuting && (
              <div className="hidden sm:flex items-center gap-2 px-2.5 py-1 rounded-full bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs max-w-md min-w-0">
                {status === 'waiting_approval' ? (
                  <AlertCircle className="w-3.5 h-3.5 text-[var(--warning)] shrink-0" />
                ) : (
                  <Loader2 className="w-3.5 h-3.5 text-[var(--accent)] animate-spin shrink-0" />
                )}
                <span className="text-[var(--text-secondary)] truncate">
                  {getConversationalStatus(status)}
                </span>
                <span className="flex items-center gap-1 shrink-0 pl-1 border-l border-[var(--border-subtle)]">
                  {status === 'paused' ? (
                    <button
                      type="button"
                      onClick={() => void resumeExecution()}
                      className="flex items-center gap-1 px-1.5 py-0.5 rounded bg-[var(--success-soft)] text-[var(--success)] text-[11px] font-medium cursor-pointer"
                      title="Resume task"
                    >
                      <Play className="w-3 h-3" /> Resume
                    </button>
                  ) : (
                    <button
                      type="button"
                      onClick={() => void pauseExecution()}
                      className="flex items-center gap-1 px-1.5 py-0.5 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] text-[11px] font-medium cursor-pointer"
                      title="Pause task"
                    >
                      <Pause className="w-3 h-3" /> Pause
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void cancelExecution()}
                    className="flex items-center gap-1 px-1.5 py-0.5 rounded bg-[var(--error-soft)] text-[var(--error)] text-[11px] font-medium cursor-pointer"
                    title="Stop task (Esc)"
                  >
                    <Square className="w-3 h-3" /> Stop
                  </button>
                </span>
              </div>
            )}

            {!isExecuting && currentGoal && status === 'failed' && activeTab === 'assistant' && (
              <span className="hidden md:inline-flex items-center gap-1.5 text-xs text-[var(--error)] whitespace-nowrap shrink-0">
                <AlertCircle className="w-3.5 h-3.5 shrink-0" /> Last task failed
              </span>
            )}
          </div>

          {executionError && (
            <div
              className="hidden lg:flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--error-soft)] border border-[var(--error-border)] text-xs text-[var(--error)] max-w-xs truncate"
              title={executionError}
            >
              <AlertCircle className="w-3.5 h-3.5 shrink-0" />
              <span className="truncate">{executionError}</span>
            </div>
          )}

          {/* Header Controls */}
          <div className="flex items-center gap-1.5 shrink-0">
            {(status === 'waiting_approval' || pendingApprovalsCount > 0) && (
              <button
                type="button"
                onClick={() => setActiveTab('assistant')}
                className="px-2.5 py-1 rounded-[var(--radius-md)] bg-[var(--warning-soft)] border border-[var(--warning-border)] text-[var(--warning)] text-xs font-medium cursor-pointer"
              >
                Approval pending{pendingApprovalsCount > 1 ? ` (${pendingApprovalsCount})` : ''}
              </button>
            )}

            <button
              type="button"
              onClick={() => setPaletteOpen(true)}
              title="Open Command Palette (Ctrl+K)"
              aria-label="Open Command Palette"
              className="hidden sm:flex items-center gap-2 h-8 px-2.5 rounded-[var(--radius-md)] bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-xs text-[var(--text-secondary)] cursor-pointer transition-colors"
            >
              <Search className="w-3.5 h-3.5 text-[var(--text-muted)]" />
              <span>Search…</span>
              <kbd className="text-[10px] font-mono text-[var(--text-muted)]">Ctrl+K</kbd>
            </button>

            <button
              type="button"
              onClick={() => {
                void safeInvoke<boolean>('toggle_wake_word_mute')
                  .then((m) => setWakeStatus((prev) => ({ ...prev, muted: Boolean(m) })))
                  .catch(() => {});
              }}
              title={`${wakeLabel} — click to ${wakeStatus.muted ? 'unmute' : 'mute'} (Ctrl+Shift+M)`}
              aria-label={wakeLabel}
              className={`flex items-center gap-1.5 h-8 px-2.5 rounded-[var(--radius-md)] text-xs border transition-colors cursor-pointer ${
                wakeStatus.muted || !wakeStatus.enabled
                  ? 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                  : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              {wakeStatus.muted || !wakeStatus.enabled ? (
                <MicOff className="w-3.5 h-3.5" />
              ) : (
                <Mic className="w-3.5 h-3.5 text-[var(--success)]" />
              )}
              <span className="hidden md:inline">{wakeLabel}</span>
            </button>

            {(activeTab === 'assistant' || activeTab === 'graph') && (
              <button
                type="button"
                onClick={() => setSplitView((v) => !v)}
                aria-pressed={splitView}
                title="Toggle split Execution Graph"
                aria-label="Toggle split Execution Graph"
                className={`flex items-center gap-1.5 h-8 px-2.5 rounded-[var(--radius-md)] text-xs border transition-colors cursor-pointer ${
                  splitView
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)] border-[var(--accent-border)]'
                    : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] border-[var(--border-subtle)]'
                }`}
              >
                <Columns className="w-3.5 h-3.5" />
                <span className="hidden lg:inline">Graph</span>
              </button>
            )}

            {isExecuting && (
              <button
                type="button"
                onClick={() => {
                  void safeInvoke('kill_switch_stop').catch((e) => {
                    useExecutionStore.setState({ error: `Emergency stop failed: ${String(e)}` });
                  });
                }}
                title="Emergency Stop Everything (Ctrl+Shift+K)"
                aria-label="Emergency Stop"
                className="flex items-center gap-1.5 h-8 px-2.5 rounded-[var(--radius-md)] text-xs font-medium bg-[var(--error)] text-white shadow-sm cursor-pointer transition-colors"
              >
                <OctagonAlert className="w-3.5 h-3.5" />
                <span>Stop</span>
              </button>
            )}
          </div>
        </header>

        {/* Workspace Body */}
        <main className="flex-1 overflow-hidden relative bg-[var(--bg-app)]">
          <ErrorBoundary fallbackTitle="View Rendering Error">
            <Suspense fallback={<ViewLoadingFallback />}>
              {activeTab === 'assistant' ? (
                splitView ? (
                  <div className="grid grid-cols-2 h-full w-full divide-x divide-[var(--border-subtle)]">
                    <div className="h-full overflow-hidden">
                      <ChatView />
                    </div>
                    <div className="h-full overflow-hidden">
                      <ExecutionGraph />
                    </div>
                  </div>
                ) : (
                  <ChatView />
                )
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
                <ActivityTimeline />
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

      {approvalOpen && (
        <div className="absolute top-14 left-1/2 -translate-x-1/2 z-40 px-3 py-1.5 rounded-full bg-[var(--warning-soft)] border border-[var(--warning-border)] text-[var(--warning)] text-xs font-medium pointer-events-none">
          Approval required — review the dialog (Esc rejects)
        </div>
      )}
      <ApprovalModal />
      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onNavigate={handleNavigate}
      />
      <ToastContainer />
    </div>
  );
};
