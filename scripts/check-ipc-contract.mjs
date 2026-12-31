// IPC Contract Test
// Extracts every command registered in `tauri::generate_handler![...]` in Rust
// and verifies every static `safeInvoke('cmd')` / `invoke('cmd')` in src/ exists.

import fs from 'node:fs';
import path from 'node:path';

const ROOT = process.cwd();
const LIB_RS = path.join(ROOT, 'src-tauri', 'src', 'lib.rs');
const SRC_DIR = path.join(ROOT, 'src');

function walk(dir, extRe, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, extRe, out);
    else if (extRe.test(entry.name)) out.push(full);
  }
  return out;
}

const libContent = fs.readFileSync(LIB_RS, 'utf8');
const handlerMatch = libContent.match(/generate_handler!\[([\s\S]*?)\]/);
if (!handlerMatch) {
  console.error('IPC contract error: could not find generate_handler![] in src-tauri/src/lib.rs');
  process.exit(1);
}

const rustCommands = new Set(
  handlerMatch[1]
    .split(',')
    .map((s) => s.replace(/\/\/[^\n]*/g, '').trim())
    .filter(Boolean)
    .map((s) => s.split('::').pop())
);

const missing = [];
const invokeRe = /\b(?:safeInvoke|invoke)\s*(?:<[^>]*>)?\s*\(\s*['"]([a-z0-9_]+)['"]/g;
const checked = new Set();

for (const file of walk(SRC_DIR, /\.(ts|tsx)$/)) {
  if (file.endsWith('tauriMock.dev.ts') || file.endsWith('tauriBridge.ts')) continue;
  const content = fs.readFileSync(file, 'utf8');
  let m;
  while ((m = invokeRe.exec(content)) !== null) {
    const cmd = m[1];
    checked.add(cmd);
    if (!rustCommands.has(cmd)) {
      missing.push({ cmd, file: path.relative(ROOT, file) });
    }
  }
}

console.log(`IPC contract: ${rustCommands.size} Rust commands, ${checked.size} frontend invoke() names checked.`);
if (missing.length > 0) {
  console.error('IPC contract MISMATCH — frontend invokes unregistered Rust commands:');
  for (const item of missing) {
    console.error(`  - ${item.cmd} (${item.file})`);
  }
  process.exit(1);
}
console.log('IPC contract: PASS');
