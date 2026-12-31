// Context Inspector & App-Specific Styling View (Phase 8)

import React, { useEffect, useState } from 'react';
import {
  Compass,
  RefreshCw,
  AppWindow,
  FolderGit2,
  Code2,
  Plus,
  Trash2,
  CheckCircle2,
  Clock,
  Zap,
  ShieldCheck,
} from 'lucide-react';
import { useContextStore } from '../../stores/contextStore';
import { usePersonalizationStore } from '../../stores/personalizationStore';
import { usePrivacyStore } from '../../stores/privacyStore';

export const ContextInspectorView: React.FC = () => {
  const { snapshot, isLoading, error: contextError, fetchSnapshot, invalidate } = useContextStore();
  const {
    profile,
    profileLoaded,
    fetchProfile,
    setAppMapping,
    removeAppMapping,
    error: personalizationError,
  } = usePersonalizationStore();
  const { policy, fetchPolicy } = usePrivacyStore();

  const [newProcess, setNewProcess] = useState('');
  const [newCasing, setNewCasing] = useState('camel_case');

  useEffect(() => {
    void fetchSnapshot();
    void fetchProfile();
    void fetchPolicy();

    // Polling snapshot every 3 seconds
    const interval = setInterval(() => {
      void fetchSnapshot();
    }, 3000);

    return () => clearInterval(interval);
  }, [fetchSnapshot, fetchProfile, fetchPolicy]);

  const handleAddMapping = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProcess.trim()) return;
    try {
      await setAppMapping(newProcess.trim().toLowerCase(), newCasing);
    } catch {
      // The store records the error (shown below); keep the input so the
      // user can retry instead of losing it.
      return;
    }
    setNewProcess('');
  };

  return (
    <div className="flex flex-col h-full bg-[var(--bg-app)] text-gray-200 p-6 space-y-6 overflow-y-auto">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
            <Compass className="w-5 h-5 text-cyan-400" />
            <span>Context Engine & Multi-Modal Grounding</span>
          </h2>
          <p className="text-xs text-gray-400 mt-1">
            Real-time Win32 window ground truth, workspace discovery, and declarative app styling mappings.
          </p>
        </div>

        <button
          onClick={() => void invalidate()}
          disabled={isLoading}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-elevated)] text-gray-300 text-xs font-medium border border-[var(--border-subtle)] transition-colors"
        >
          <RefreshCw className={`w-3.5 h-3.5 text-cyan-400 ${isLoading ? 'animate-spin' : ''}`} />
          <span>Refresh Context</span>
        </button>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6 max-w-5xl">
        {/* Failures must be visible: a rejected mapping used to stay
            "applied" in the UI while the backend kept the old one. */}
        {contextError && (
          <div className="md:col-span-2 p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs">
            Context snapshot could not be refreshed: {contextError}
          </div>
        )}
        {personalizationError && (
          <div className="md:col-span-2 p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs">
            Style mapping was not applied: {personalizationError}
          </div>
        )}
        {/* Active Application Ground Truth */}
        <div className="p-5 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
              <AppWindow className="w-4 h-4 text-cyan-400" />
              <span>Active Foreground Window</span>
            </div>
            <span
              className={`text-[10px] px-2 py-0.5 rounded-md border flex items-center gap-1 ${
                contextError
                  ? 'bg-amber-500/15 text-amber-300 border-amber-500/30'
                  : 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30'
              }`}
              title={snapshot?.captured_at_utc ? `Captured ${snapshot.captured_at_utc}` : undefined}
            >
              <Clock className="w-3 h-3" />
              {contextError && snapshot
                ? `Stale — captured ${new Date(snapshot.captured_at_utc).toLocaleTimeString()}`
                : `TTL: ${snapshot?.ttl_seconds || 5}s`}
            </span>
          </div>

          <div className="space-y-3 text-xs">
            <div className="p-3.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-1.5">
              <div className="text-[11px] text-gray-400">Process Name</div>
              <div className="font-mono font-bold text-gray-100 text-sm">
                {snapshot?.foreground_app?.process_name || 'None / Restricted'}
              </div>
            </div>

            <div className="p-3.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-1.5">
              <div className="text-[11px] text-gray-400">Window Title</div>
              <div className="text-gray-200 font-medium truncate">
                {snapshot?.window_title || 'None / Query Denied by PrivacyGate'}
              </div>
            </div>

            <div className="flex items-center justify-between px-1 text-[11px] text-gray-400">
              <span>Process ID (PID):</span>
              <span className="font-mono text-gray-300">
                {snapshot?.foreground_app?.process_id || 'N/A'}
              </span>
            </div>
          </div>
        </div>

        {/* Detected Workspace Root */}
        <div className="p-5 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
              <FolderGit2 className="w-4 h-4 text-[var(--accent)]" />
              <span>Project & Workspace Context</span>
            </div>
            {snapshot?.workspace?.is_git_repo && (
              <span className="text-[10px] px-2 py-0.5 rounded-md bg-[var(--accent-soft)] text-[var(--accent)] border border-[var(--accent-border)]">
                Git Repository
              </span>
            )}
          </div>

          <div className="space-y-3 text-xs">
            <div className="p-3.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-1.5">
              <div className="text-[11px] text-gray-400">Project Directory</div>
              <div className="font-mono font-bold text-gray-100 truncate">
                {snapshot?.workspace?.root_path || 'No local repository detected'}
              </div>
            </div>

            <div className="p-3.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] space-y-1.5">
              <div className="text-[11px] text-gray-400">Active Git Branch</div>
              <div className="font-mono font-semibold text-[var(--accent)]">
                {snapshot?.workspace?.git_branch || 'main / detached'}
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* App Style Casing Mappings */}
      <div className="p-5 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4 max-w-5xl">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
            <Code2 className="w-4 h-4 text-emerald-400" />
            <span>Declarative App Casing Mappings (Personalization)</span>
          </div>
          <span className="text-[11px] text-gray-400">
            Auto-applied in Smart Dictation when casing mode is set to <b>Auto</b>
          </span>
        </div>

        {/* Add mapping form */}
        <form onSubmit={handleAddMapping} className="flex gap-2 text-xs">
          <input
            type="text"
            maxLength={256}
            disabled={!profileLoaded}
            value={newProcess}
            onChange={(e) => setNewProcess(e.target.value)}
            placeholder="Process name (e.g. idea64.exe, nvim.exe)"
            className="flex-1 px-3 py-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-gray-200 font-mono focus:outline-none focus:border-[var(--accent-border)]"
          />
          <select
            disabled={!profileLoaded}
            value={newCasing}
            onChange={(e) => setNewCasing(e.target.value)}
            className="px-3 py-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-gray-200 font-mono focus:outline-none focus:border-[var(--accent-border)]"
          >
            <option value="camel_case">camelCase</option>
            <option value="snake_case">snake_case</option>
            <option value="kebab_case">kebab-case</option>
            <option value="pascal_case">PascalCase</option>
            <option value="normal">Normal Text</option>
          </select>
          <button
            type="submit"
            disabled={!profileLoaded}
            className="flex items-center gap-1 px-3 py-2 rounded-xl bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] text-white font-medium transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>Add</span>
          </button>
        </form>

        {/* Mapping list */}
        <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-2.5 pt-2">
          {profile?.app_mappings.map((mapping) => (
            <div
              key={mapping.process_name}
              className="flex items-center justify-between p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs font-mono"
            >
              <div className="truncate pr-2">
                <span className="text-gray-200 font-semibold">{mapping.process_name}</span>
                <span className="text-[var(--accent)] block text-[10px]">{mapping.dev_case_mode}</span>
              </div>
              <button
                type="button"
                disabled={!profileLoaded}
                onClick={() => {
                  void removeAppMapping(mapping.process_name).catch(() => undefined);
                }}
                className="text-gray-500 hover:text-rose-400 transition-colors p-1"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            </div>
          ))}
        </div>
      </div>

      {/* Privacy Gate Signal Transparency */}
      <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-2 max-w-5xl">
        <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
          <ShieldCheck className="w-4 h-4 text-emerald-400" />
          <span>Privacy Gate Signal Status for Context Ingestion</span>
        </div>
        <p className="text-[11px] text-gray-400 leading-relaxed">
          The Context Engine strictly requests signals under purpose tags. Current permissions:{' '}
          <span className={policy.allow_window_inspection ? 'text-emerald-300' : 'text-rose-400'}>
            Window Title ({policy.allow_window_inspection ? 'Allowed' : 'Blocked'})
          </span>
          ,{' '}
          <span className={policy.allow_workspace_inspection ? 'text-emerald-300' : 'text-rose-400'}>
            Workspace Path ({policy.allow_workspace_inspection ? 'Allowed' : 'Blocked'})
          </span>
          ,{' '}
          <span className={policy.allow_screen_capture ? 'text-emerald-300' : 'text-rose-400'}>
            Screen Content ({policy.allow_screen_capture ? 'Allowed' : 'Blocked'})
          </span>
          .
        </p>
      </div>
    </div>
  );
};
