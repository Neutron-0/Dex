// Navigation Reachability Test
// Extracts every tab ID from VALID_TABS in src/layout/tabUtils.ts and verifies
// each tab is actively navigated to (not merely matched in highlight arrays).

import fs from 'node:fs';
import path from 'node:path';

const ROOT = process.cwd();
const tabUtils = fs.readFileSync(path.join(ROOT, 'src/layout/tabUtils.ts'), 'utf8');
const validMatch = tabUtils.match(/const VALID_TABS[\s\S]*?new Set<TabType>\(\[([\s\S]*?)\]\)/);
if (!validMatch) {
  console.error('Nav reachability error: could not parse VALID_TABS from src/layout/tabUtils.ts');
  process.exit(1);
}

const tabs = validMatch[1]
  .split(',')
  .map((s) => s.trim().replace(/['"]/g, ''))
  .filter(Boolean);

// Strip matchTabs lines so highlight-only arrays cannot mask unreachable pages.
const sources = [
  'src/layout/Sidebar.tsx',
  'src/features/summon/SummonWindow.tsx',
  'src/components/CommandPalette.tsx',
  'src/features/settings/SettingsView.tsx',
  'src/features/history/UnifiedHistoryView.tsx',
]
  .map((f) => fs.readFileSync(path.join(ROOT, f), 'utf8').replace(/matchTabs:\s*\[[^\]]*\]/g, ''))
  .join('\n');

const unreachable = [];
for (const tab of tabs) {
  // 'conversations' is folded directly into unified History ('activity')
  if (tab === 'conversations') continue;
  const re = new RegExp(
    `(?:id:\\s*|openMainTab\\(|onNavigate\\(|detail:\\s*|setActiveTab\\(|onOpenTab\\(|\\[\\s*)['"]${tab}['"]`
  );
  if (!re.test(sources)) {
    unreachable.push(tab);
  }
}

console.log(`Nav reachability: ${tabs.length} tabs checked.`);
if (unreachable.length > 0) {
  console.error('Nav reachability FAILED — unreachable pages:');
  for (const t of unreachable) console.error(`  - ${t}`);
  process.exit(1);
}
console.log('Nav reachability: PASS (every page has a real navigation control)');
