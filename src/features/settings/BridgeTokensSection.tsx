import React, { useEffect, useState } from 'react';
import { KeyRound, Loader2, RefreshCw, ShieldCheck, Trash2 } from 'lucide-react';
import { tauriService } from '../../services/tauri';
import type { BridgeTokenScope, BridgeTokenStatus } from '../../types/settings';

interface ScopeRowProps {
  scope: BridgeTokenScope;
  title: string;
  detail: string;
  active: boolean;
  busy: boolean;
  onGenerate: (scope: BridgeTokenScope) => void;
  onRevoke: (scope: BridgeTokenScope) => void;
}

const ScopeRow: React.FC<ScopeRowProps> = ({ scope, title, detail, active, busy, onGenerate, onRevoke }) => (
  <div className="flex items-start justify-between gap-3 px-3.5 py-2.5 rounded-[var(--radius-md)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)]">
    <div className="min-w-0">
      <span className="text-xs font-semibold text-[var(--text-primary)] block">
        {title}{' '}
        <span className={active ? 'text-[var(--success)]' : 'text-[var(--text-muted)]'}>
          {active ? '· active' : '· none'}
        </span>
      </span>
      <span className="text-xs text-[var(--text-muted)] block mt-0.5">{detail}</span>
    </div>
    <div className="flex gap-1.5 shrink-0">
      <button
        type="button"
        disabled={busy}
        onClick={() => onGenerate(scope)}
        className="px-2.5 py-1 rounded-[var(--radius-sm)] bg-[var(--bg-surface)] hover:bg-[var(--bg-hover)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)] disabled:opacity-55 flex items-center gap-1 cursor-pointer"
        title={active ? 'Rotate: invalidates the previous token immediately' : 'Generate a new token'}
      >
        {busy ? <Loader2 className="w-3 h-3 animate-spin" /> : <RefreshCw className="w-3 h-3" />}
        {active ? 'Rotate' : 'Generate'}
      </button>
      {active && (
        <button
          type="button"
          disabled={busy}
          onClick={() => onRevoke(scope)}
          className="px-2.5 py-1 rounded-[var(--radius-sm)] bg-[var(--error-soft)] hover:bg-[var(--error)]/20 border border-[var(--error-border)] text-xs text-[var(--error)] disabled:opacity-55 flex items-center gap-1 cursor-pointer"
          title="Revoke this token immediately"
        >
          <Trash2 className="w-3 h-3" /> Revoke
        </button>
      )}
    </div>
  </div>
);

/**
 * Scoped bridge tokens (least-privilege credentials for external clients).
 *
 * The full-access token lives in bridge.token and is never shown here.
 * Scoped tokens can be handed to an agent/script integration without
 * granting raw click/type/hotkey injection around the autonomy policy:
 * goal tokens only start executions, read tokens only poll status.
 * A generated value is returned exactly once — afterwards only its
 * presence is known.
 */
export const BridgeTokensSection: React.FC = () => {
  const [status, setStatus] = useState<BridgeTokenStatus | null>(null);
  // Per-scope busy + fresh-token state: a single slot let a second generate
  // overwrite the first's shown-once token (valid but never displayed).
  const [busyScopes, setBusyScopes] = useState<Partial<Record<BridgeTokenScope, boolean>>>({});
  const [freshTokens, setFreshTokens] = useState<Partial<Record<BridgeTokenScope, string>>>({});
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    tauriService
      .getBridgeTokenStatus()
      .then((s) => {
        if (!cancelled) setStatus(s);
      })
      .catch((e: unknown) => {
        if (!cancelled) setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const applyStatus = (scope: BridgeTokenScope, active: boolean) => {
    setStatus((prev) => ({
      has_goal_token: scope === 'goal' ? active : (prev?.has_goal_token ?? false),
      has_read_token: scope === 'read' ? active : (prev?.has_read_token ?? false),
    }));
  };

  const handleGenerate = async (scope: BridgeTokenScope) => {
    setBusyScopes((prev) => ({ ...prev, [scope]: true }));
    setError(null);
    try {
      const value = await tauriService.generateBridgeToken(scope);
      setFreshTokens((prev) => ({ ...prev, [scope]: value }));
      applyStatus(scope, true);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setBusyScopes((prev) => ({ ...prev, [scope]: false }));
    }
  };

  const handleRevoke = async (scope: BridgeTokenScope) => {
    setBusyScopes((prev) => ({ ...prev, [scope]: true }));
    setError(null);
    try {
      await tauriService.revokeBridgeToken(scope);
      applyStatus(scope, false);
      setFreshTokens((prev) => ({ ...prev, [scope]: undefined }));
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setBusyScopes((prev) => ({ ...prev, [scope]: false }));
    }
  };

  return (
    <div className="p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
      <div className="flex items-center gap-2">
        <KeyRound className="w-4 h-4 text-[var(--accent)]" />
        <div>
          <label className="text-xs font-semibold text-[var(--text-primary)] block">Bridge Scoped Tokens</label>
          <p className="text-[11px] text-[var(--text-secondary)]">
            Least-privilege tokens for scripts/agents calling the local bridge (127.0.0.1:32123).
            The full-access token stays in bridge.token and is never displayed.
          </p>
        </div>
      </div>

      <div className="grid gap-1.5">
        <ScopeRow
          scope="goal"
          title="Goal token"
          detail="POST /api/goal only — starts executions that still pass autonomy + approval gates."
          active={status?.has_goal_token ?? false}
          busy={busyScopes.goal ?? false}
          onGenerate={handleGenerate}
          onRevoke={handleRevoke}
        />
        <ScopeRow
          scope="read"
          title="Read token"
          detail="GET /api/status only — CPU/memory/battery polling. No screenshots, no actuation."
          active={status?.has_read_token ?? false}
          busy={busyScopes.read ?? false}
          onGenerate={handleGenerate}
          onRevoke={handleRevoke}
        />
      </div>

      {(['goal', 'read'] as BridgeTokenScope[]).map(
        (scope) =>
          freshTokens[scope] && (
            <div
              key={scope}
              className="p-3 rounded-xl bg-emerald-600/10 border border-emerald-500/40 space-y-1.5"
            >
              <p className="text-[11px] text-emerald-200 flex items-center gap-1.5">
                <ShieldCheck className="w-3.5 h-3.5" />
                New {scope} token — shown once, copy it now:
              </p>
              <input
                readOnly
                value={freshTokens[scope]}
                onFocus={(e) => e.currentTarget.select()}
                className="w-full px-2 py-1.5 rounded-lg bg-[var(--bg-app)] border border-[var(--border-subtle)] text-xs font-mono text-emerald-100 outline-none"
              />
              <p className="text-[10px] text-[var(--text-secondary)]">
                Send it as <span className="font-mono">X-Dex-Auth: &lt;token&gt;</span> or{' '}
                <span className="font-mono">Authorization: Bearer &lt;token&gt;</span>. Rotating replaces it immediately.
              </p>
            </div>
          )
      )}

      {error && <p className="text-[11px] text-rose-300">{error}</p>}
    </div>
  );
};
