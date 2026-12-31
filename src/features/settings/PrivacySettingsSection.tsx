import React, { useState } from 'react';
import { Lock, Mic, Eye, Terminal, RotateCcw, ShieldCheck } from 'lucide-react';
import { PrivacyPolicy } from '../../types/privacy';

interface PrivacySettingsSectionProps {
  policy: PrivacyPolicy;
  onUpdatePolicy: (patch: Partial<PrivacyPolicy>) => Promise<void>;
  onResetOnboarding: () => Promise<void>;
  /** False while the backend policy is unknown — editing then would write
   *  the local defaults over the user's permissions. */
  policyLoaded?: boolean;
}

export const PrivacySettingsSection: React.FC<PrivacySettingsSectionProps> = ({
  policy,
  onUpdatePolicy,
  onResetOnboarding,
  policyLoaded = true,
}) => {
  const [resetError, setResetError] = useState<string | null>(null);

  // The store rethrows on failure (the error is shown by the parent view);
  // swallow it here so the toggle never produces an unhandled rejection.
  const applyPatch = (patch: Partial<PrivacyPolicy>) => {
    void onUpdatePolicy(patch).catch(() => undefined);
  };

  const handleResetOnboarding = async () => {
    setResetError(null);
    try {
      await onResetOnboarding();
    } catch (e: unknown) {
      setResetError(String(e));
    }
  };

  return (
  <div className="p-5 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
    <div className="flex items-center justify-between">
      <div className="flex items-center gap-2 text-xs font-semibold text-[var(--text-primary)]">
        <Lock className="w-4 h-4 text-[var(--accent)]" />
        <span>Privacy Gate & Signal Permissions</span>
      </div>
      <button
        onClick={() => void handleResetOnboarding()}
        className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[var(--bg-input)] hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] text-[11px] font-medium border border-[var(--border-subtle)] transition-colors"
      >
        <RotateCcw className="w-3 h-3 text-[var(--accent)]" />
        <span>Rerun Setup Wizard</span>
      </button>
    </div>
    {resetError && (
      <p className="text-[11px] text-rose-300">Could not reset setup wizard: {resetError}</p>
    )}
    {!policyLoaded && (
      <p className="text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded-lg px-3 py-2">
        The current privacy policy could not be loaded — these toggles are disabled so your permissions
        are not overwritten with defaults.
      </p>
    )}

    <div className="space-y-2.5">
      <label className="flex items-start gap-3 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
        <input
          type="checkbox"
          checked={policy.allow_audio_capture}
          onChange={(e) => applyPatch({ allow_audio_capture: e.target.checked })}
          disabled={!policyLoaded}
          className="mt-0.5 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)]"
        />
        <div className="flex-1 text-xs">
          <div className="font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
            <Mic className="w-3.5 h-3.5 text-[var(--accent)]" />
            <span>Audio Capture (Microphone)</span>
          </div>
          <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
            Permits local Vosk speech-to-text processing on F8/F9 voice hotkeys.
          </p>
        </div>
      </label>

      <label className="flex items-start gap-3 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
        <input
          type="checkbox"
          checked={policy.allow_window_inspection}
          onChange={(e) => applyPatch({ allow_window_inspection: e.target.checked })}
          disabled={!policyLoaded}
          className="mt-0.5 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)]"
        />
        <div className="flex-1 text-xs">
          <div className="font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
            <Eye className="w-3.5 h-3.5 text-cyan-400" />
            <span>Active Window Title Query</span>
          </div>
          <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
            Permits Dex to query active window title for context-aware developer casing.
          </p>
        </div>
      </label>

      <label className="flex items-start gap-3 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
        <input
          type="checkbox"
          checked={policy.allow_agent_observation}
          onChange={(e) => applyPatch({ allow_agent_observation: e.target.checked })}
          disabled={!policyLoaded}
          className="mt-0.5 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)]"
        />
        <div className="flex-1 text-xs">
          <div className="font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
            <Terminal className="w-3.5 h-3.5 text-amber-400" />
            <span>External Coding Agent Awareness</span>
          </div>
          <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
            Permits non-invasive observation of Cursor IDE and Claude Code CLI processes.
          </p>
        </div>
      </label>

      <label className="flex items-start gap-3 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
        <input
          type="checkbox"
          checked={policy.allow_screen_capture}
          onChange={(e) => applyPatch({ allow_screen_capture: e.target.checked })}
          disabled={!policyLoaded}
          className="mt-0.5 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)]"
        />
        <div className="flex-1 text-xs">
          <div className="font-semibold text-[var(--text-primary)]">
            <span>Screen Capture Tool</span>
          </div>
          <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
            Permits execution of the desktop screenshot tool on user command.
          </p>
        </div>
      </label>

      <label className="flex items-start gap-3 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
        <input
          type="checkbox"
          checked={policy.allow_bridge_actuation ?? false}
          onChange={(e) => applyPatch({ allow_bridge_actuation: e.target.checked })}
          disabled={!policyLoaded}
          className="mt-0.5 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)]"
        />
        <div className="flex-1 text-xs">
          <div className="font-semibold text-[var(--text-primary)]">
            <span>Local Bridge Input Injection</span>
          </div>
          <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
            Allows token-authenticated local API clients to inject keystrokes, hotkeys, clicks,
            and app launches (/api/type, /api/hotkey, /api/click, /api/app). Off by default —
            the bridge token alone is not consent for keystroke injection.
          </p>
        </div>
      </label>

      <label className="flex items-start gap-3 p-3 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] cursor-pointer">
        <input
          type="checkbox"
          checked={policy.local_only_mode}
          onChange={(e) => applyPatch({ local_only_mode: e.target.checked })}
          disabled={!policyLoaded}
          className="mt-0.5 rounded border-gray-700 bg-[var(--bg-app)] text-[var(--accent)]"
        />
        <div className="flex-1 text-xs">
          <div className="font-semibold text-[var(--success)] flex items-center gap-1.5">
            <ShieldCheck className="w-3.5 h-3.5" />
            <span>Strict Local-Only Mode</span>
          </div>
          <p className="text-[var(--text-secondary)] text-[11px] mt-0.5">
            Guarantees zero network cloud egress. All tools and voice models execute locally.
          </p>
        </div>
      </label>
    </div>
  </div>
  );
};
