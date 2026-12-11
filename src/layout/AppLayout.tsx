import React, { useState, useEffect, Suspense, lazy } from 'react';
import { Sidebar, TabType } from './Sidebar';
import { ChatView } from '../features/chat/ChatView';
import { ExecutionGraph } from '../features/graph/ExecutionGraph';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { useExecutionStore } from '../stores/executionStore';
import { useOnboardingStore } from '../stores/onboardingStore';
import { Columns, AlertCircle, CheckCircle2, Loader2, Sparkles } from 'lucide-react';

const ActivityTimeline = lazy(() => import('../features/timeline/ActivityTimeline').then(m => ({ default: m.ActivityTimeline })));
const AgentMonitorView = lazy(() => import('../features/agents/AgentMonitorView').then(m => ({ default: m.AgentMonitorView })));
const ContextInspectorView = lazy(() => import('../features/context/ContextInspectorView').then(m => ({ default: m.ContextInspectorView })));
const ModelManagementView = lazy(() => import('../features/models/ModelManagementView').then(m => ({ default: m.ModelManagementView })));
const MemoryView = lazy(() => import('../features/memory/MemoryView').then(m => ({ default: m.MemoryView })));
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
  const [activeTab, setActiveTab] = useState<TabType>('chat');
  const [splitView, setSplitView] = useState<boolean>(true);
  const { currentExecution, status } = useExecutionStore();
  const { status: onboardingStatus } = useOnboardingStore();
  useEffect(() => {
    const handleNavigate = (e: Event) => {
      const customEvent = e as CustomEvent<TabType>;
      if (customEvent.detail) {
        setActiveTab(customEvent.detail);
      }
    };
    window.addEventListener('dex:navigate-tab', handleNavigate);

    let unlistenIpc: (() => void) | undefined;
    let cancelled = false;
    void import('../services/tauriBridge').then(({ safeListen }) =>
      safeListen<TabType>('dex:navigate-tab', (ev) => {
        if (ev.payload) {
          setActiveTab(ev.payload);
        }
      }).then((fn) => {
        unlistenIpc = fn;
        if (cancelled) fn();
      })
    );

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
                : activeTab === 'agents'
                ? 'Coding Agent Observation'
                : activeTab === 'context'
                ? 'Context Engine & Grounding'
                : activeTab === 'models'
                ? 'Local Model Management'
                : activeTab}
            </span>

            {/* Active Execution Banner */}
            {currentExecution && (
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
                  <strong className="text-gray-200">{currentExecution.goal}</strong>
                </span>
                <span className="text-[10px] text-violet-300 font-mono uppercase shrink-0">
                  [{status}]
                </span>
              </div>
            )}
          </div>

          {/* View Toggles */}
          <div className="flex items-center gap-2">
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
              ) : activeTab === 'agents' ? (
                <AgentMonitorView />
              ) : activeTab === 'context' ? (
                <ContextInspectorView />
              ) : activeTab === 'models' ? (
                <ModelManagementView />
              ) : activeTab === 'memory' ? (
                <MemoryView />
              ) : activeTab === 'diagnostics' ? (
                <AttentionDiagnostics />
              ) : (
                <SettingsView />
              )}
            </Suspense>
          </ErrorBoundary>
        </main>
      </div>
    </div>
  );
};
