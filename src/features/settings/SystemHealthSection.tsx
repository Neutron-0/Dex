// System Health: hardware preflight, log access and update check.
//
// This is the "can this machine run Dex, and is it up to date" panel. It is
// shared by Settings and by the final onboarding step so a first-run user sees
// the same facts a support engineer would ask for.

import React, { useCallback, useEffect, useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FolderOpen,
  RefreshCw,
  Trash2,
  XCircle,
} from 'lucide-react';
import { tauriService } from '../../services/tauri';
import {
  checkForUpdate,
  installUpdate,
  relaunchApp,
  type UpdateInfo,
  type UpdateProgress,
} from '../../services/updaterService';
import type { PreflightReport, PreflightStatus } from '../../types/onboarding';
import { useExecutionStore } from '../../stores/executionStore';
import { useChatStore } from '../../stores/chatStore';
import { useTimelineStore } from '../../stores/timelineStore';
import { useGraphStore } from '../../stores/graphStore';

// After a backend data wipe, clear the in-memory projections immediately
// (deleted runs must not stay on screen until restart). A running
// execution is left alone — its live state is not history yet.
function clearProjectionsAfterDelete(): boolean {
  const cleared = useExecutionStore.getState().clearLoadedExecution();
  if (cleared) {
    useChatStore.setState({
      approvalDialog: null,
      messages: [
        {
          id: 'welcome',
          role: 'assistant',
          content: 'Hello! I am Dex, your ambient AI companion. How can I help you on Windows today?',
          timestamp: Date.now(),
        },
      ],
    });
    // Timeline and graph projections must die with the wipe too, or the
    // next snapshot merge resurrects deleted activities on screen.
    useTimelineStore.getState().clearLocal();
    useGraphStore.setState({ nodes: [], edges: [], selectedNodeId: null, graphExecutionId: null, isInspectorOpen: false });
  }
  return cleared;
}

const statusIcon: Record<PreflightStatus, React.ReactNode> = {
  ok: <CheckCircle2 className="w-4 h-4 text-emerald-400" />,
  warn: <AlertTriangle className="w-4 h-4 text-amber-400" />,
  fail: <XCircle className="w-4 h-4 text-rose-400" />,
};

const statusLabel: Record<PreflightStatus, string> = {
  ok: 'Ready',
  warn: 'Attention',
  fail: 'Blocked',
};

const statusText: Record<PreflightStatus, string> = {
  ok: 'text-emerald-300',
  warn: 'text-amber-300',
  fail: 'text-rose-300',
};

export const SystemHealthSection: React.FC = () => {
  const [report, setReport] = useState<PreflightReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [logDir, setLogDir] = useState<string>('');
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateError, setUpdateError] = useState<string>('');
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const [dataMessage, setDataMessage] = useState('');

  const [preflightError, setPreflightError] = useState('');
  const preflightSeqRef = React.useRef(0);

  const runPreflight = useCallback(async () => {
    const seq = ++preflightSeqRef.current;
    setLoading(true);
    setPreflightError('');
    try {
      const next = await tauriService.runPreflight();
      if (seq !== preflightSeqRef.current) return;
      setReport(next);
    } catch (err) {
      if (seq !== preflightSeqRef.current) return;
      // Drop the previous report: a failed recheck left the stale "Ready"
      // summary on screen as if it were current. Reported in its own
      // state, not under the updater heading.
      setReport(null);
      setPreflightError(String(err));
    } finally {
      if (seq === preflightSeqRef.current) {
        setLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    void runPreflight();
    void tauriService
      .getLogDirectory()
      .then(setLogDir)
      .catch(() => setLogDir(''));
  }, [runPreflight]);

  const onCheckUpdate = async () => {
    setCheckingUpdate(true);
    setUpdateError('');
    try {
      const found = await checkForUpdate();
      setUpdate(found);
    } catch (err) {
      setUpdateError(String(err));
    } finally {
      setCheckingUpdate(false);
    }
  };

  // Synchronous in-flight guard: the Install button disables only once
  // progress is set (first plugin event), so a rapid double-click could
  // start two concurrent installs on the same handle.
  const installingRef = React.useRef(false);

  const onInstall = async () => {
    if (!update || installingRef.current) return;
    installingRef.current = true;
    setUpdateError('');
    setProgress({ downloaded: 0, phase: 'downloading' });
    try {
      await installUpdate(update, setProgress);
    } catch (err) {
      setUpdateError(String(err));
      // Clear progress so Install is re-enabled for a retry; previously a
      // failed download left progress non-null and the button permanently
      // disabled with no way to retry or re-check.
      setProgress(null);
      installingRef.current = false;
      return;
    }
    // Installed. Relaunch is a SEPARATE step: if it fails, the update is
    // already on disk — say so and keep the done state instead of
    // reporting an install failure and re-enabling a reinstall.
    try {
      await relaunchApp();
    } catch (err) {
      setUpdateError(
        `Update installed, but automatic restart failed (${String(err)}). Restart Dex manually to finish updating.`
      );
      setUpdate(null);
    }
  };

  return (
    <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
      <div className="flex items-center justify-between">
        <div>
          <h3 className="text-xs font-semibold text-[var(--text-primary)]">System Health & Updates</h3>
          <p className="text-[11px] text-[var(--text-muted)] mt-0.5">
            Hardware, runtime, logs and application updates.
          </p>
        </div>
        <button
          onClick={() => void runPreflight()}
          disabled={loading}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-input)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-secondary)] disabled:opacity-50"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
          Re-check
        </button>
      </div>

      {preflightError && (
        <p className="text-[11px] text-rose-300 break-words">Preflight check failed: {preflightError}</p>
      )}

      {report && (
        <div className="space-y-2">
          <div className="flex items-center gap-2 text-[11px]">
            {statusIcon[report.status]}
            <span className={`font-medium ${statusText[report.status]}`}>
              {statusLabel[report.status]}
            </span>
            <span className="text-[var(--text-muted)]">
              checked {new Date(report.generated_at).toLocaleTimeString()}
            </span>
          </div>
          <ul className="space-y-1.5">
            {report.checks.map((check) => (
              <li key={check.id} className="flex items-start gap-2 text-[11px] leading-snug">
                <span className="mt-0.5">{statusIcon[check.status]}</span>
                <span className="min-w-0">
                  <span className="text-[var(--text-secondary)] font-medium">{check.label}</span>
                  <span className="text-[var(--text-muted)]"> — {check.detail}</span>
                  {check.advice && (
                    <span className="block text-amber-300/80">{check.advice}</span>
                  )}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}

      <div className="flex items-center justify-between gap-3 border-t border-[var(--border-subtle)] pt-3">
        <div className="min-w-0">
          <div className="text-[11px] text-[var(--text-secondary)] font-medium">Diagnostic logs</div>
          <div className="text-[10px] text-[var(--text-muted)] truncate font-mono" title={logDir}>
            {logDir || 'unavailable'}
          </div>
        </div>
        <button
          onClick={() => {
            // Surface the failure instead of letting the rejection escape.
            void tauriService.openLogDirectory().catch((err: unknown) => {
              setUpdateError(`Could not open the log folder: ${String(err)}`);
            });
          }}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-input)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-secondary)] shrink-0"
        >
          <FolderOpen className="w-3.5 h-3.5" />
          Open folder
        </button>
      </div>

      <div className="flex items-center justify-between gap-3 border-t border-[var(--border-subtle)] pt-3">
        <div className="min-w-0">
          <div className="text-[11px] text-[var(--text-secondary)] font-medium">Application updates</div>
          <div className="text-[10px] text-[var(--text-muted)]">
            {progress
              ? progress.phase === 'downloading'
                ? `Downloading ${Math.round((progress.downloaded / Math.max(progress.total ?? 1, 1)) * 100)}%`
                : progress.phase === 'installing'
                  ? 'Verifying and installing…'
                  : 'Update installed, restarting…'
              : update
                ? `Version ${update.version} available`
                : 'Signed updates from GitHub Releases'}
          </div>
        </div>
        {update ? (
          <button
            onClick={() => void onInstall()}
            disabled={Boolean(progress)}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[11px] text-white shrink-0 disabled:opacity-60"
          >
            <Download className="w-3.5 h-3.5" />
            Install
          </button>
        ) : (
          <button
            onClick={() => void onCheckUpdate()}
            disabled={checkingUpdate}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-input)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-secondary)] shrink-0 disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdate ? 'animate-spin' : ''}`} />
            Check
          </button>
        )}
      </div>

      {updateError && (
        <p className="text-[10px] text-rose-300/90 break-words">{updateError}</p>
      )}

      <div className="border-t border-[var(--border-subtle)] pt-3 space-y-2">
        <div className="text-[11px] text-[var(--text-secondary)] font-medium">Your data</div>
        <p className="text-[10px] text-[var(--text-muted)] leading-relaxed">
          Export is a readable copy (API keys redacted). Deleting history keeps settings and
          your provider key; deleting everything also clears them and requires re-entering the
          key. Restart Dex afterwards for a clean state.
        </p>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={async () => {
              try {
                const dir = await tauriService.exportUserData();
                setDataMessage(`Exported to ${dir}`);
              } catch (err) {
                setDataMessage(String(err));
              }
            }}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-input)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-secondary)]"
          >
            <Download className="w-3.5 h-3.5" />
            Export data
          </button>
          <button
            onClick={async () => {
              if (!window.confirm('Delete execution history, memory, dictionary and timeline? Settings stay.')) return;
              try {
                await tauriService.deleteUserData(false);
                const cleared = clearProjectionsAfterDelete();
                setDataMessage(
                  cleared
                    ? 'History deleted. The current view has been cleared.'
                    : 'History deleted. A running execution was left untouched.'
                );
              } catch (err) {
                // A partial wipe may already have deleted backend data:
                // clear the in-memory projections anyway (still refuses
                // while an execution is live) so they cannot resurrect it.
                clearProjectionsAfterDelete();
                setDataMessage(String(err));
              }
            }}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] hover:bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[11px] text-rose-300"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Delete history
          </button>
          <button
            onClick={async () => {
              const first = window.confirm(
                'Delete ALL local data, including settings and the encrypted API key? This cannot be undone.'
              );
              if (!first) return;
              const second = window.confirm('Really delete everything? You will need to re-enter your provider key.');
              if (!second) return;
              try {
                await tauriService.deleteUserData(true);
                clearProjectionsAfterDelete();
                setDataMessage('All local data deleted. Restart Dex and complete onboarding again.');
              } catch (err) {
                clearProjectionsAfterDelete();
                setDataMessage(String(err));
              }
            }}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-elevated)] hover:bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[11px] text-rose-300"
          >
            <AlertTriangle className="w-3.5 h-3.5" />
            Delete everything
          </button>
        </div>
        {dataMessage && <p className="text-[10px] text-[var(--text-secondary)] break-words">{dataMessage}</p>}
      </div>
    </div>
  );
};
