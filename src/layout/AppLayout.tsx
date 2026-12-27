import React, { useState, useEffect, Suspense, lazy } from 'react';
import { Sidebar, TabType } from './Sidebar';
import { resolveInitialTab } from './tabUtils';
import { ChatView } from '../features/chat/ChatView';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { useExecutionStore } from '../stores/executionStore';
import { useChatStore } from '../stores/chatStore';
import { ApprovalModal } from '../features/chat/ApprovalModal';
import { useOnboardingStore } from '../stores/onboardingStore';
import { safeListen, safeInvoke } from '../services/tauriBridge';
import { Columns, AlertCircle, CheckCircle2, Loader2, Sparkles, Pause, Play, Square, Mic, MicOff, History, OctagonAlert } from 'lucide-react';

const ExecutionGraph = lazy(() => import('../features/graph/ExecutionGraph').then(m => ({ default: m.ExecutionGraph })));

const ActivityTimeline = lazy(() => import('../features/timeline/ActivityTimeline').then(m => ({ default: m.ActivityTimeline })));
const HistoryView = lazy(() => import('../features/history/HistoryView').then(m => ({ default: m.HistoryView })));
const AgentMonitorView = lazy(() => import('../features/agents/AgentMonitorView').then(m => ({ default: m.AgentMonitorView })));
const ContextInspectorView = lazy(() => import('../features/context/ContextInspectorView').then(m => ({ default: m.ContextInspectorView })));
const MemoryView = lazy(() => import('../features/memory/MemoryView').then(m => ({ default: m.MemoryView })));
const SchedulerView = lazy(() => import('../features/scheduler/SchedulerView').then(m => ({ default: m.SchedulerView })));
const AttentionDiagnostics = lazy(() => import('../features/attention/AttentionDiagnostics').then(m => ({ default: m.AttentionDiagnostics })));
const SettingsView = lazy(() => import('../features/settings/SettingsView').then(m => ({ default: m.SettingsView })));
const SkillsView = lazy(() => import('../features/skills/SkillsView').then(m => ({ default: m.SkillsView })));
const OnboardingWizard = lazy(() => import('../features/onboarding/OnboardingWizard').then(m => ({ default: m.OnboardingWizard })));

const ViewLoadingFallback: React.FC = () => (
  <div className="flex h-full w-full items-center justify-center bg-[#0b0c10]">
    <Loader2 className="w-6 h-6 text-violet-400 animate-spin" />
  </div>
);

export const AppLayout: React.FC = () => {
  const [activeTab, setActiveTab] = useState<TabType>(() =>
    typeof window !== 'undefined' ? resolveInitialTab(window.location.search) : 'chat'
  );
  const [splitView, setSplitView] = useState<boolean>(true);
  const [wakeMuted, setWakeMuted] = useState(false);

  useEffect(() => {
    void safeInvoke<{ muted: boolean }>('get_wake_word_status')
      .then((s) => setWakeMuted(Boolean(s?.muted)))
      .catch(() => {});
  }, []);
  // Per-field selectors: subscribing to the whole store rerendered the
  // entire layout (incl. the workspace) on every execution-store tick.
  const status = useExecutionStore((s) => s.status);
  const isExecuting = useExecutionStore((s) => s.isExecuting);
  const executionError = useExecutionStore((s) => s.error);
  const pauseExecution = useExecutionStore((s) => s.pauseExecution);
  const resumeExecution = useExecutionStore((s) => s.resumeExecution);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);
  const currentGoal = useExecutionStore((s) => s.currentExecution?.goal);
  const approvalOpen = useChatStore((s) => s.approvalDialog?.isOpen ?? false);
  const { status: onboardingStatus, error: onboardingError, fetchStatus: refetchOnboarding } =
    useOnboardingStore();
  useEffect(() => {
    // Whitelist nav targets: IPC/DOM payloads are cast to TabType without
    // validation, and an unknown string silently fell through to the
    // Settings view.
    const TAB_NAMES: TabType[] = [
      'chat', 'graph', 'skills', 'timeline', 'history', 'agents',
      'context', 'memory', 'scheduler', 'settings', 'diagnostics',
    ];
    const isTab = (v: unknown): v is TabType =>
      typeof v === 'string' && (TAB_NAMES as string[]).includes(v);
    const handleNavigate = (e: Event) => {
      const customEvent = e as CustomEvent<TabType>;
      if (isTab(customEvent.detail)) {
        setActiveTab(customEvent.detail);
      }
    };
    window.addEventListener('dex:navigate-tab', handleNavigate);

    let unlistenIpc: (() => void) | undefined;
    let cancelled = false;
    void safeListen<unknown>('dex:navigate-tab', (ev) => {
      if (isTab(ev.payload)) {
        setActiveTab(ev.payload);
      }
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

  return (
    <div className="flex h-screen w-screen bg-[#0b0c10] text-[#c5c6c7] overflow-hidden relative">
      {/* Onboarding Wizard Overlay (First-run) */}
      {!onboardingStatus.is_completed && (
        <Suspense fallback={null}>
          <OnboardingWizard />
        </Suspense>
      )}
      {/* Status check failed: completion state is unknown. Say so with a
          retry instead of silently assuming "completed" (a first-run
          user with broken IPC would otherwise never see the wizard). */}
      {onboardingStatus.is_completed && onboardingError && (
        <div className="absolute top-0 left-0 right-0 z-40 flex items-center justify-center gap-3 bg-rose-600/15 border-b border-rose-500/40 px-4 py-2 text-xs text-rose-200">
          <span>Could not check first-run setup status: {onboardingError}</span>
          <button
            type="button"
            onClick={() => void refetchOnboarding()}
            className="px-2.5 py-1 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/40 font-medium"
          >
            Retry
          </button>
        </div>
      )}

      {/* Left Sidebar */}
      <Sidebar activeTab={activeTab} setActiveTab={setActiveTab} />

      {/* Main Workspace */}
      <div className="flex-1 flex flex-col h-full overflow-hidden">
        {/* Top Header / Activity Status Bar */}
        <header className="h-12 border-b border-[#1e2030] bg-[#11121c] px-4 flex items-center justify-between select-none shrink-0">
          <div className="flex items-center gap-3 overflow-hidden">
            <span className="text-xs font-semibold text-gray-200 capitalize">
              {activeTab === 'diagnostics'
                ? 'Attention Diagnostics'
                : activeTab === 'timeline'
                ? 'Activity Timeline'
                : activeTab === 'history'
                ? 'Execution History'
                : activeTab === 'agents'
                ? 'Coding Agent Observation'
                : activeTab === 'context'
                ? 'Context Engine & Grounding'
                : activeTab}
            </span>

            {/* Active Execution Banner */}
            {currentGoal && (
              <div className="flex items-center gap-2.5 px-2.5 py-1 rounded-full bg-[#181926] border border-[#2b2d42] text-[11px] max-w-md truncate">
                {status === 'executing' || status === 'planning' ? (
                  <Loader2 className="w-3 h-3 text-violet-400 animate-spin shrink-0" />
                ) : status === 'completed' ? (
                  <CheckCircle2 className="w-3 h-3 text-emerald-400 shrink-0" />
                ) : status === 'failed' ? (
                  <AlertCircle className="w-3 h-3 text-rose-400 shrink-0" />
                ) : (
                  <Sparkles className="w-3 h-3 text-violet-400 shrink-0" />
                )}
                <span className="text-gray-400 truncate">
                  <strong className="text-gray-200">{currentGoal}</strong>
                </span>
                <span className="text-[10px] text-violet-300 font-mono uppercase shrink-0">
                  [{status}]
                </span>
                {/* Persistent emergency controls (all tabs): previously
                    Pause/Stop lived only in the scrolling Chat transcript. */}
                {isExecuting && (
                  <span className="flex items-center gap-1 shrink-0">
                    {status === 'paused' ? (
                      <button
                        onClick={() => void resumeExecution()}
                        className="flex items-center gap-1 px-2 py-0.5 rounded-md bg-emerald-600/25 text-emerald-300 hover:bg-emerald-600/40 text-[10px] font-semibold"
                        title="Resume execution"
                      >
                        <Play className="w-3 h-3" /> Resume
                      </button>
                    ) : (
                      <button
                        onClick={() => void pauseExecution()}
                        className="flex items-center gap-1 px-2 py-0.5 rounded-md bg-[#23243a] text-amber-300 hover:bg-[#2e2f4a] text-[10px] font-semibold"
                        title="Pause execution"
                      >
                        <Pause className="w-3 h-3" /> Pause
                      </button>
                    )}
                    <button
                      onClick={() => void cancelExecution()}
                      className="flex items-center gap-1 px-2 py-0.5 rounded-md bg-rose-600/25 text-rose-300 hover:bg-rose-600/40 text-[10px] font-semibold"
                      title="Stop execution (Esc)"
                    >
                      <Square className="w-3 h-3" /> Stop
                    </button>
                  </span>
                )}
              </div>
            )}
          </div>

          {/* Execution control failures must be visible: a refused pause,
              resume, cancel or approval used to fail silently. */}
          {executionError && (
            <div
              className="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-rose-600/15 border border-rose-500/40 text-[11px] text-rose-300 max-w-md truncate"
              title={executionError}
            >
              <AlertCircle className="w-3 h-3 shrink-0" />
              <span className="truncate">{executionError}</span>
            </div>
          )}

          {/* Home Controls: Approvals, History, Mute, Stop */}
          <div className="flex items-center gap-2">
            {status === 'waiting_approval' && (
              <button
                onClick={() => setActiveTab('chat')}
                className="px-2.5 py-1 rounded-lg bg-amber-600/20 border border-amber-500/40 text-amber-300 text-[11px] font-medium"
              >
                Approval Pending
              </button>
            )}
            <button
              onClick={() => setActiveTab('history')}
              className="flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] text-gray-300 hover:text-white bg-[#161724] border border-[#23253a]"
              title="Execution History"
            >
              <History className="w-3.5 h-3.5" />
              <span>History</span>
            </button>
            <button
              onClick={() => {
                void safeInvoke<boolean>('toggle_wake_word_mute')
                  .then((m) => setWakeMuted(Boolean(m)))
                  .catch(() => {});
              }}
              className={`flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] border transition-colors ${
                wakeMuted
                  ? 'bg-rose-600/20 border-rose-500/40 text-rose-300'
                  : 'bg-[#161724] border-[#23253a] text-gray-300 hover:text-white'
              }`}
              title="Toggle wake-word mute (Ctrl+Shift+M)"
            >
              {wakeMuted ? <MicOff className="w-3.5 h-3.5" /> : <Mic className="w-3.5 h-3.5" />}
              <span>{wakeMuted ? 'Muted' : 'Listening'}</span>
            </button>
            <button
              onClick={() => {
                void safeInvoke('kill_switch_stop').catch(() => {});
              }}
              className="flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] bg-rose-600/25 hover:bg-rose-600/40 border border-rose-500/40 text-rose-200 font-semibold"
              title="Emergency Stop Everything (Ctrl+Shift+K)"
            >
              <OctagonAlert className="w-3.5 h-3.5" />
              <span>Stop</span>
            </button>
            {(activeTab === 'chat' || activeTab === 'graph') && (
              <button
                onClick={() => setSplitView(!splitView)}
                className={`flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs transition-colors ${
                  splitView
                    ? 'bg-violet-600/20 text-violet-300 border border-violet-500/30'
                    : 'text-gray-400 hover:text-gray-200 bg-[#161724]'
                }`}
                title="Toggle Split View (Chat + Graph)"
              >
                <Columns className="w-3.5 h-3.5" />
                <span className="text-[11px] font-medium">Split View</span>
              </button>
            )}
          </div>
        </header>

        {/* Workspace Body */}
        <main className="flex-1 overflow-hidden relative">
          <ErrorBoundary fallbackTitle="View Rendering Error">
            <Suspense fallback={<ViewLoadingFallback />}>
              {activeTab === 'chat' ? (
                splitView ? (
                  <div className="grid grid-cols-2 h-full w-full divide-x divide-[#1e2030]">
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
              ) : activeTab === 'graph' ? (
                <ExecutionGraph />
              ) : activeTab === 'skills' ? (
                <SkillsView />
              ) : activeTab === 'timeline' ? (
                <ActivityTimeline />
              ) : activeTab === 'history' ? (
                <HistoryView />
              ) : activeTab === 'agents' ? (
                <AgentMonitorView />
              ) : activeTab === 'context' ? (
                <ContextInspectorView />
              ) : activeTab === 'memory' ? (
                <MemoryView />
              ) : activeTab === 'scheduler' ? (
                <SchedulerView />
              ) : activeTab === 'diagnostics' ? (
                <AttentionDiagnostics />
              ) : (
                <SettingsView />
              )}
            </Suspense>
          </ErrorBoundary>
        </main>
      </div>

      {/* Approval gate at app root: previously mounted only inside ChatView,
          so switching tabs stranded a parked execution with no visible
          approve/reject path. Also surface a hint in the header banner. */}
      {approvalOpen && (
        <div className="absolute top-14 left-1/2 -translate-x-1/2 z-40 px-3 py-1.5 rounded-full bg-amber-500/20 border border-amber-400/50 text-amber-200 text-[11px] font-semibold pointer-events-none">
          Approval required — review the dialog (Esc rejects)
        </div>
      )}
      <ApprovalModal />
    </div>
  );
};
