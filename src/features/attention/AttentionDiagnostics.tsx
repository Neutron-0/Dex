import React, { useEffect } from 'react';
import { useAttentionStore } from '../../stores/attentionStore';
import {
  Activity,
  Bell,
  BellOff,
  Shield,
  Zap,
  RotateCcw,
  Check,
} from 'lucide-react';
import type { AttentionMode } from '../../types/attention';

export const AttentionDiagnostics: React.FC = () => {
  const { mode, diagnostics, isLoading, error, setMode, fetchDiagnostics } = useAttentionStore();

  useEffect(() => {
    void fetchDiagnostics();
    const interval = setInterval(() => {
      void fetchDiagnostics();
    }, 3000);
    return () => clearInterval(interval);
  }, [fetchDiagnostics]);

  const modes: { id: AttentionMode; label: string; icon: React.ReactNode; desc: string }[] = [
    {
      id: 'normal',
      label: 'Normal',
      icon: <Bell className="w-4 h-4 text-emerald-400" />,
      desc: 'Adaptive notifications with per-event cooldowns',
    },
    {
      id: 'focused',
      label: 'Focused',
      icon: <Zap className="w-4 h-4 text-[var(--accent)]" />,
      desc: 'Surfaces only errors, approvals, and subtle pet gestures',
    },
    {
      id: 'silent',
      label: 'Silent',
      icon: <BellOff className="w-4 h-4 text-amber-400" />,
      desc: 'Suppresses banners and audio; pet reacts to approvals only',
    },
    {
      id: 'do_not_disturb',
      label: 'Do Not Disturb',
      icon: <Shield className="w-4 h-4 text-rose-400" />,
      desc: 'Complete ambient silence; critical alarms only',
    },
  ];

  return (
    <div className="flex flex-col h-full bg-[var(--bg-app)] text-gray-200">
      {/* Header */}
      <div className="px-6 py-4 border-b border-[var(--border-subtle)] flex items-center justify-between bg-[var(--bg-elevated)]">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] flex items-center justify-center text-[var(--accent)]">
            <Activity className="w-4 h-4" />
          </div>
          <div>
            <h1 className="text-sm font-semibold text-gray-100">Attention & Diagnostics</h1>
            <p className="text-[11px] text-gray-400">
              Developer-only attention policy state and telemetry
            </p>
          </div>
        </div>

        <button
          onClick={() => void fetchDiagnostics()}
          disabled={isLoading}
          className="p-2 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-gray-400 hover:text-gray-200 border border-[var(--border-subtle)] text-xs transition-colors"
          title="Refresh Diagnostics"
        >
          <RotateCcw className={`w-3.5 h-3.5 ${isLoading ? 'animate-spin' : ''}`} />
        </button>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-6 space-y-6">
        {error && (
          <div className="p-4 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs">
            {error}
          </div>
        )}

        {/* Attention Mode Selector */}
        <div className="space-y-3">
          <h2 className="text-xs font-semibold text-gray-300 uppercase tracking-wider">
            Active Attention Policy Mode
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {modes.map((m) => {
              const active = mode === m.id;
              return (
                <button
                  key={m.id}
                  onClick={() => {
                    void setMode(m.id).catch(() => undefined);
                  }}
                  className={`flex items-start gap-3 p-3.5 rounded-2xl border text-left transition-all ${
                    active
                      ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] shadow-lg shadow-[var(--accent)]'
                      : 'bg-[var(--bg-surface)] border-[var(--border-subtle)] hover:border-[var(--border-strong)]'
                  }`}
                >
                  <div className="p-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] shrink-0">
                    {m.icon}
                  </div>
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-semibold text-gray-200">{m.label}</span>
                      {active && <Check className="w-3.5 h-3.5 text-[var(--accent)]" />}
                    </div>
                    <p className="text-[11px] text-gray-400 mt-0.5">{m.desc}</p>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        {/* Telemetry Cards */}
        <div className="grid grid-cols-2 gap-4">
          <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)]">
            <span className="text-[11px] text-gray-400 font-medium">
              Total Activities Processed
            </span>
            <div className="text-2xl font-bold font-mono text-gray-100 mt-1">
              {diagnostics?.total_activities_processed ?? 0}
            </div>
            <p className="text-[10px] text-gray-500 mt-1">
              Normalized milestones from Execution Engine and Voice
            </p>
          </div>

          <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)]">
            <span className="text-[11px] text-gray-400 font-medium">
              Notifications Suppressed
            </span>
            <div className="text-2xl font-bold font-mono text-[var(--accent)] mt-1">
              {diagnostics?.total_notifications_suppressed ?? 0}
            </div>
            <p className="text-[10px] text-gray-500 mt-1">
              Deduplicated or routed quietly to timeline
            </p>
          </div>
        </div>

        {/* Recent Decisions Audit */}
        <div className="space-y-3">
          <h2 className="text-xs font-semibold text-gray-300 uppercase tracking-wider">
            Recent Attention Decisions ({diagnostics?.recent_decisions.length ?? 0})
          </h2>

          <div className="space-y-2">
            {!diagnostics || diagnostics.recent_decisions.length === 0 ? (
              <div className="p-6 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-center text-gray-500 text-xs">
                No decisions evaluated yet.
              </div>
            ) : (
              diagnostics.recent_decisions.map((dec, idx) => (
                <div
                  key={idx}
                  className="flex items-start justify-between gap-3 p-3.5 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs"
                >
                  <div className="space-y-1">
                    <div className="flex items-center gap-2">
                      <span className="font-semibold text-gray-200">
                        {dec.chosen_action.type}
                      </span>
                      {dec.cooldown_active && (
                        <span className="px-1.5 py-0.2 rounded bg-amber-500/15 text-amber-300 text-[10px] border border-amber-500/30">
                          Cooldown Active
                        </span>
                      )}
                      <span className="text-[10px] font-mono text-gray-500">
                        Mode: {dec.mode_applied}
                      </span>
                    </div>
                    <p className="text-[11px] text-gray-400">{dec.reason}</p>
                  </div>
                  <span className="text-[10px] font-mono text-gray-500 shrink-0">
                    {new Date(dec.timestamp_ms).toLocaleTimeString()}
                  </span>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
