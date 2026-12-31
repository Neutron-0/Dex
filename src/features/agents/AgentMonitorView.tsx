import React, { useEffect } from 'react';
import { useAgentStore } from '../../stores/agentStore';
import {
  Bot,
  RotateCcw,
  ShieldCheck,
  CheckCircle2,
  AlertTriangle,
  XCircle,
  Play,
  Loader2,
  Terminal,
  Code2,
} from 'lucide-react';
import type { AgentState, AgentType } from '../../types/agents';

export const AgentMonitorView: React.FC = () => {
  const {
    sessions,
    installations,
    isLoading,
    sessionsError,
    installationsError,
    fetchSessions,
    fetchInstallations,
  } = useAgentStore();

  useEffect(() => {
    void fetchSessions();
    void fetchInstallations();
    const interval = setInterval(() => {
      void fetchSessions();
      void fetchInstallations();
    }, 3000);
    return () => clearInterval(interval);
  }, [fetchSessions, fetchInstallations]);

  const getStateBadge = (state: AgentState) => {
    switch (state) {
      case 'working':
        return {
          badge: 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30',
          icon: <Loader2 className="w-3.5 h-3.5 animate-spin text-cyan-400" />,
          label: 'Working',
        };
      case 'waiting':
        return {
          badge: 'bg-amber-500/15 text-amber-300 border-amber-500/30',
          icon: <AlertTriangle className="w-3.5 h-3.5 text-amber-400 animate-pulse" />,
          label: 'Waiting for Input',
        };
      case 'completed':
        return {
          badge: 'bg-emerald-500/15 text-emerald-300 border-emerald-500/30',
          icon: <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400" />,
          label: 'Completed',
        };
      case 'failed':
        return {
          badge: 'bg-rose-500/15 text-rose-300 border-rose-500/30',
          icon: <XCircle className="w-3.5 h-3.5 text-rose-400" />,
          label: 'Error',
        };
      case 'idle':
        return {
          badge: 'bg-neutral-800 text-neutral-400 border-neutral-700',
          icon: <Play className="w-3.5 h-3.5 text-neutral-400" />,
          label: 'Idle',
        };
      default:
        return {
          badge: 'bg-neutral-800 text-neutral-400 border-neutral-700',
          icon: <Bot className="w-3.5 h-3.5 text-neutral-400" />,
          label: 'Unknown',
        };
    }
  };

  const getAgentIcon = (type: AgentType) => {
    switch (type) {
      case 'cursor':
        return <Code2 className="w-4 h-4 text-[var(--accent)]" />;
      case 'claude_code':
        return <Terminal className="w-4 h-4 text-amber-400" />;
    }
  };

  const getAgentName = (type: AgentType) => {
    switch (type) {
      case 'cursor':
        return 'Cursor IDE';
      case 'claude_code':
        return 'Claude Code CLI';
    }
  };

  return (
    <div className="flex flex-col h-full bg-[var(--bg-app)] text-gray-200">
      {/* Header */}
      <div className="px-6 py-4 border-b border-[var(--border-subtle)] flex items-center justify-between bg-[var(--bg-elevated)]">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] flex items-center justify-center text-[var(--accent)]">
            <Bot className="w-4 h-4" />
          </div>
          <div>
            <h1 className="text-sm font-semibold text-gray-100">External Coding Agents</h1>
            <p className="text-[11px] text-gray-400">
              Non-invasive ambient observation for Cursor and Claude Code
            </p>
          </div>
        </div>

        <button
          onClick={() => {
            void fetchSessions();
            void fetchInstallations();
          }}
          disabled={isLoading}
          className="p-2 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-gray-400 hover:text-gray-200 border border-[var(--border-subtle)] text-xs transition-colors"
          title="Refresh Agent Sessions"
        >
          <RotateCcw className={`w-3.5 h-3.5 ${isLoading ? 'animate-spin' : ''}`} />
        </button>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-6 space-y-6">
        {sessionsError && (
          <div className="p-4 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs">
            Session refresh failed: {sessionsError}
          </div>
        )}
        {installationsError && (
          <div className="p-4 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs">
            Installation detection failed (badges below may be stale): {installationsError}
          </div>
        )}

        {/* Detected Installations */}
        <div className="space-y-3">
          <h2 className="text-xs font-semibold text-gray-300 uppercase tracking-wider">
            Detected Agent Installations
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {installations.map((inst, idx) => (
              <div
                key={idx}
                className="flex items-start gap-3 p-3.5 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)]"
              >
                <div className="p-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] shrink-0">
                  {getAgentIcon(inst.agent_type)}
                </div>
                <div className="flex-1 min-w-0">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-gray-200">
                      {getAgentName(inst.agent_type)}
                    </span>
                    <span
                      className={`text-[10px] px-2 py-0.5 rounded-md border font-medium ${
                        inst.is_installed
                          ? 'bg-emerald-500/15 text-emerald-300 border-emerald-500/30'
                          : 'bg-neutral-800 text-neutral-400 border-neutral-700'
                      }`}
                    >
                      {inst.is_installed ? 'Installed' : 'Not Detected'}
                    </span>
                  </div>
                  {inst.executable_path && (
                    <p className="text-[10px] font-mono text-gray-500 truncate mt-1">
                      {inst.executable_path}
                    </p>
                  )}
                </div>
              </div>
            ))}
          </div>
        </div>

        {/* Active Observed Sessions */}
        <div className="space-y-3">
          <h2 className="text-xs font-semibold text-gray-300 uppercase tracking-wider">
            Observed Agent Activity
          </h2>

          {sessions.length === 0 ? (
            <div className="p-6 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-center text-gray-500 text-xs">
              No active agent sessions detected. When you use Cursor or Claude Code, Dex will
              ambiently observe their milestones here.
            </div>
          ) : (
            <div className="space-y-3">
              {sessions.map((session) => {
                const badge = getStateBadge(session.status.state);
                return (
                  <div
                    key={session.id}
                    className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3"
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-2.5">
                        <div className="p-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-subtle)]">
                          {getAgentIcon(session.agent_type)}
                        </div>
                        <span className="text-xs font-semibold text-gray-200">
                          {getAgentName(session.agent_type)}
                        </span>
                      </div>

                      <div className="flex items-center gap-2">
                        <span
                          className={`flex items-center gap-1.5 px-2.5 py-1 rounded-lg border text-xs font-medium ${badge.badge}`}
                        >
                          {badge.icon}
                          {badge.label}
                        </span>
                      </div>
                    </div>

                    {/* Confidence Meter */}
                    <div className="space-y-1">
                      <div className="flex items-center justify-between text-[10px]">
                        <span className="text-gray-400">Observation Confidence</span>
                        <span className="font-mono text-[var(--accent)]">
                          {Math.round(session.status.confidence * 100)}%
                        </span>
                      </div>
                      <div className="w-full bg-[var(--bg-elevated)] rounded-full h-1.5 overflow-hidden">
                        <div
                          className="h-full bg-gradient-to-r from-[var(--accent)] to-cyan-400 transition-all duration-300"
                          style={{ width: `${Math.max(5, session.status.confidence * 100)}%` }}
                        />
                      </div>
                    </div>

                    {/* Evidence Snippet */}
                    {session.status.last_evidence && (
                      <div className="p-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs">
                        <span className="text-[10px] text-gray-400 font-medium uppercase tracking-wider block mb-0.5">
                          Latest Evidence ({session.status.last_evidence.source})
                        </span>
                        <p className="text-gray-300 font-mono text-[11px]">
                          {session.status.last_evidence.description}
                        </p>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Data Contract & Privacy Assurance */}
        <div className="p-4 rounded-2xl bg-[var(--accent-soft)] border border-[var(--accent-border)] flex items-start gap-3 text-xs">
          <ShieldCheck className="w-5 h-5 text-[var(--accent)] shrink-0 mt-0.5" />
          <div className="space-y-1">
            <h3 className="font-semibold text-[var(--accent)]">Minimal Observation Privacy Guarantee</h3>
            <p className="text-gray-400 leading-relaxed text-[11px]">
              Dex adheres to a strict zero-scraping data contract. Dex never captures full prompts,
              file diffs, clipboard content, source code, or screenshots from external coding agents.
              Only declared process states and incremental log markers are observed.
            </p>
          </div>
        </div>
      </div>
    </div>
  );
};
