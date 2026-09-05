// Master Application Layout with Split View Support

import React, { useState, useEffect } from 'react';
import { Sidebar, TabType } from './Sidebar';
import { ChatView } from '../features/chat/ChatView';
import { ExecutionGraph } from '../features/graph/ExecutionGraph';
import { ActivityTimeline } from '../features/timeline/ActivityTimeline';
import { AgentMonitorView } from '../features/agents/AgentMonitorView';
import { ContextInspectorView } from '../features/context/ContextInspectorView';
import { ModelManagementView } from '../features/models/ModelManagementView';
import { MemoryView } from '../features/memory/MemoryView';
import { AttentionDiagnostics } from '../features/attention/AttentionDiagnostics';
import { SettingsView } from '../features/settings/SettingsView';
import { SkillsView } from '../features/skills/SkillsView';
import { OnboardingWizard } from '../features/onboarding/OnboardingWizard';
import { ErrorBoundary } from '../components/ErrorBoundary';
import { useExecutionStore } from '../stores/executionStore';
import { useOnboardingStore } from '../stores/onboardingStore';
import { Columns, AlertCircle, CheckCircle2, Loader2, Sparkles } from 'lucide-react';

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
    return () => window.removeEventListener('dex:navigate-tab', handleNavigate);
  }, []);

  return (
    <div className="flex h-screen w-screen bg-[#0b0c10] text-[#c5c6c7] overflow-hidden relative">
      {/* Onboarding Wizard Overlay (First-run) */}
      {!onboardingStatus.is_completed && <OnboardingWizard />}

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
          </ErrorBoundary>
        </main>
      </div>
    </div>
  );
};
