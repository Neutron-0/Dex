export type TabType =
  | 'assistant'
  | 'conversations'
  | 'automations'
  | 'memory'
  | 'voice'
  | 'capture'
  | 'meetings'
  | 'skills'
  | 'activity'
  | 'settings'
  | 'graph'
  | 'context'
  | 'agents'
  | 'diagnostics';

const LEGACY_TAB_MAP: Record<string, TabType> = {
  chat: 'assistant',
  scheduler: 'automations',
  timeline: 'activity',
  history: 'activity',
};

const VALID_TABS: ReadonlySet<string> = new Set<TabType>([
  'assistant',
  'conversations',
  'automations',
  'memory',
  'voice',
  'capture',
  'meetings',
  'skills',
  'activity',
  'settings',
  'graph',
  'context',
  'agents',
  'diagnostics',
]);

export function normalizeTab(raw: unknown): TabType | null {
  if (typeof raw !== 'string') return null;
  const trimmed = raw.trim().toLowerCase();
  if (Object.prototype.hasOwnProperty.call(LEGACY_TAB_MAP, trimmed)) {
    return LEGACY_TAB_MAP[trimmed];
  }
  if (VALID_TABS.has(trimmed)) {
    return trimmed as TabType;
  }
  return null;
}

/**
 * Resolve the initial dashboard tab from `window.location.search`.
 * Supports both new assistant-first tab names and legacy deep links
 * (`?tab=chat`, `?tab=scheduler`, `?tab=timeline`, `?tab=history`).
 */
export function resolveInitialTab(search: string): TabType {
  try {
    const tab = new URLSearchParams(search).get('tab');
    return normalizeTab(tab) ?? 'assistant';
  } catch {
    return 'assistant';
  }
}

export function getTabLabel(tab: TabType): string {
  switch (tab) {
    case 'assistant':
      return 'Assistant';
    case 'conversations':
      return 'Conversations';
    case 'automations':
      return 'Automations';
    case 'memory':
      return 'Memory';
    case 'voice':
      return 'Voice & Dictation';
    case 'capture':
      return 'Capture & Annotate';
    case 'meetings':
      return 'Meetings';
    case 'skills':
      return 'Skills';
    case 'activity':
      return 'Activity';
    case 'settings':
      return 'Settings';
    case 'graph':
      return 'Execution Graph';
    case 'context':
      return 'Context Inspector';
    case 'agents':
      return 'Coding Agents';
    case 'diagnostics':
      return 'Attention Diagnostics';
  }
}
