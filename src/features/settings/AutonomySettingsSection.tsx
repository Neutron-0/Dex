import React from 'react';
import { ShieldCheck } from 'lucide-react';
import type { AppSettings } from '../../types/settings';
import { AUTONOMY_TIER_OPTIONS, describeAutonomyTier } from './autonomyTiers';

interface AutonomySettingsSectionProps {
  settings: AppSettings;
  onChange: (patch: Partial<AppSettings>) => void;
}

/**
 * Autonomy ceiling (persisted, applied without restart).
 *
 * Raising the ceiling is impossible by design: Tier 3 still requires approval
 * and Tier 4 stays blocked, so this control can only *tighten* what Dex does
 * unattended.
 */
export const AutonomySettingsSection: React.FC<AutonomySettingsSectionProps> = ({
  settings,
  onChange,
}) => {
  const active = describeAutonomyTier(settings.max_autonomous_tier);

  return (
    <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
      <div className="flex items-center gap-2">
        <ShieldCheck className="w-4 h-4 text-emerald-400" />
        <div>
          <label className="text-xs font-semibold text-gray-200 block">Autonomy Ceiling</label>
          <p className="text-[11px] text-gray-400">
            What Dex may do without asking. Persisted and applied immediately — it can be tightened but
            never raised past workspace operations.
          </p>
        </div>
      </div>

      <div className="grid gap-1.5">
        {AUTONOMY_TIER_OPTIONS.map((option) => {
          const selected = active.value === option.value;
          return (
            <button
              key={option.value}
              type="button"
              onClick={() => onChange({ max_autonomous_tier: option.value })}
              className={`text-left px-3 py-2 rounded-xl border transition-colors ${
                selected
                  ? 'bg-emerald-600/15 border-emerald-500/40 text-emerald-200'
                  : 'bg-[#1c1d2e] border-[#2d2f47] text-gray-300 hover:bg-[#23263b]'
              }`}
            >
              <span className="text-[11px] font-semibold block">{option.label}</span>
              <span className="text-[10px] block mt-0.5 opacity-80">{option.detail}</span>
            </button>
          );
        })}
      </div>

      <button
        type="button"
        role="switch"
        aria-checked={settings.require_plan_approval ?? false}
        onClick={() => onChange({ require_plan_approval: !(settings.require_plan_approval ?? false) })}
        className={`w-full text-left px-3 py-2 rounded-xl border transition-colors ${
          settings.require_plan_approval
            ? 'bg-emerald-600/15 border-emerald-500/40 text-emerald-200'
            : 'bg-[#1c1d2e] border-[#2d2f47] text-gray-300 hover:bg-[#23263b]'
        }`}
      >
        <span className="text-[11px] font-semibold block">
          Plan approval gate {settings.require_plan_approval ? '· on' : '· off'}
        </span>
        <span className="text-[10px] block mt-0.5 opacity-80">
          Planned runs (no LLM) stop before the first step and ask you to approve the whole plan.
          In live agent runs, the first tool call asks first instead. Rejecting either fails the
          run before anything executes.
        </span>
      </button>

      <p className="text-[10px] text-gray-500">
        Unsaved changes apply when you press Save. Tier 3 actions always prompt, Tier 4 is always blocked.
      </p>
    </div>
  );
};
