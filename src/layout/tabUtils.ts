import type { TabType } from './Sidebar';

const VALID_TABS: ReadonlySet<string> = new Set<TabType>([
  'chat',
  'graph',
  'skills',
  'timeline',
  'history',
  'agents',
  'context',
  'memory',
  'scheduler',
  'settings',
  'diagnostics',
]);

/**
 * Resolve the initial dashboard tab from `window.location.search`.
 * Used when `main` is lazily created via `show_main_window_tab` so
 * first-open navigation from the desktop pet does not race `emitTo`.
 */
export function resolveInitialTab(search: string): TabType {
  try {
    const tab = new URLSearchParams(search).get('tab');
    if (tab && VALID_TABS.has(tab)) {
      return tab as TabType;
    }
  } catch {
    // Ignore malformed query strings
  }
  return 'chat';
}
