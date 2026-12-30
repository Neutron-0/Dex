import React from 'react';
import { ShieldCheck } from 'lucide-react';
import type { AppSettings } from '../../types/settings';
import { AUTONOMY_TIER_OPTIONS, describeAutonomyTier } from './autonomyTiers';
import { Switch } from '../../components/ui';

interface AutonomySettingsSectionProps {
  settings: AppSettings;
  onChange: (patch: Partial<AppSettings>) => void;
}

export const AutonomySettingsSection: React.FC<AutonomySettingsSectionProps> = ({
  settings,
  onChange,
}) => {
  const active = describeAutonomyTier(settings.max_autonomous_tier);

  return (
    <fieldset className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
      <div className="flex items-start gap-2.5">
        <ShieldCheck className="w-4 h-4 text-[var(--success)] mt-0.5 shrink-0" />
        <div>
          <legend className="text-[13px] font-semibold text-[var(--text-primary)]">
            Autonomy Ceiling
          </legend>
          <p className="text-xs text-[var(--text-muted)] mt-0.5">
            What Dex may do without asking. Can be tightened anytime, never raised past workspace operations.
          </p>
        </div>
      </div>

      <div className="grid gap-2" role="radiogroup" aria-label="Autonomy ceiling">
        {AUTONOMY_TIER_OPTIONS.map((option) => {
          const selected = active.value === option.value;
          return (
            <button
              key={option.value}
              type="button"
              role="radio"
              aria-checked={selected}
              onClick={() => onChange({ max_autonomous_tier: option.value })}
              className={`text-left px-3.5 py-2.5 rounded-[var(--radius-md)] border transition-colors cursor-pointer ${
                selected
                  ? 'bg-[var(--success-soft)] border-[var(--success-border)] text-[var(--text-primary)]'
                  : 'bg-[var(--bg-elevated)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]'
              }`}
            >
              <span className="text-xs font-semibold block">{option.label}</span>
              <span className="text-xs block mt-0.5 text-[var(--text-muted)]">{option.detail}</span>
            </button>
          );
        })}
      </div>

      <div className="pt-2 border-t border-[var(--border-subtle)]">
        <Switch
          label="Require plan approval before running"
          description="Ask you to review and approve the full plan before any step executes."
          checked={settings.require_plan_approval ?? false}
          onChange={(v) => onChange({ require_plan_approval: v })}
        />
      </div>

      <p className="text-xs text-[var(--text-muted)]">
        High-risk actions always prompt for approval; blocked actions remain disabled.
      </p>
    </fieldset>
  );
};
