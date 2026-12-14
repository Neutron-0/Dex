// Autonomy ceiling options shown in Settings.
//
// Mirrors the Rust `AutonomyTier` ceiling: tier0..tier2 are the only
// configurable values; Tier 3 (external/sensitive) always asks and Tier 4 is
// always blocked, so those are deliberately not offered.

export interface AutonomyTierOption {
  value: 'tier0' | 'tier1' | 'tier2';
  label: string;
  detail: string;
}

export const AUTONOMY_TIER_OPTIONS: AutonomyTierOption[] = [
  {
    value: 'tier0',
    label: 'Observations only',
    detail: 'Read-only inspection (windows, screenshots, UIA/DOM, stats). Every click, keystroke, hotkey, app launch or file change asks first.',
  },
  {
    value: 'tier1',
    label: 'Reversible UI actions',
    detail: 'Focus, scroll, snap, tab switching, memory writes and friendly app launches run without asking. Clicks, typing, hotkeys, tab closing, terminal commands and file changes always ask first.',
  },
  {
    value: 'tier2',
    label: 'Workspace operations (default)',
    detail: 'Adds workspace file operations inside authorized workspaces to the policy. File edits and code changes still ask once per step; externally consequential actions always ask, and destructive actions stay blocked.',
  },
];

export function describeAutonomyTier(value: string | null | undefined): AutonomyTierOption {
  return AUTONOMY_TIER_OPTIONS.find((option) => option.value === value) ?? AUTONOMY_TIER_OPTIONS[2];
}
