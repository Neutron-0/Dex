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
    detail: 'Read-only inspection (windows, screenshots, UIA/DOM, stats). Every click, keystroke or file change asks first.',
  },
  {
    value: 'tier1',
    label: 'Reversible UI actions',
    detail: 'Focus, clicks, typing, scrolling and hotkeys run without asking. File writes, builds and app launches ask first.',
  },
  {
    value: 'tier2',
    label: 'Workspace operations (default)',
    detail: 'File edits/builds inside authorized workspaces also run without asking. Externally consequential actions (Tier 3) always ask; destructive Tier 4 stays blocked.',
  },
];

export function describeAutonomyTier(value: string | null | undefined): AutonomyTierOption {
  return AUTONOMY_TIER_OPTIONS.find((option) => option.value === value) ?? AUTONOMY_TIER_OPTIONS[2];
}
