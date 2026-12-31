// Design Rules Guard
// Fails if raw hex colors, banned icons/blur, or banned marketing copy re-enter src/.

import fs from 'node:fs';
import path from 'node:path';

const ROOT = process.cwd();
const SRC_DIR = path.join(ROOT, 'src');

function walk(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, out);
    else if (/\.(ts|tsx)$/.test(entry.name)) out.push(full);
  }
  return out;
}

const HEX_RE = /#[0-9a-fA-F]{3,8}\b/g;
const BANNED_RE = /\b(Sparkles|backdrop-blur|Good morning|Dex is ready to help|seamless|powerful|intelligent)\b/i;

const errors = [];
for (const file of walk(SRC_DIR)) {
  const rel = path.relative(ROOT, file);
  const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/);
  lines.forEach((line, i) => {
    const hex = line.match(HEX_RE);
    if (hex) errors.push(`${rel}:${i + 1} raw hex color: ${hex.join(', ')}`);
    const banned = line.match(BANNED_RE);
    if (banned) errors.push(`${rel}:${i + 1} banned pattern: ${banned[0]}`);
  });
}

if (errors.length > 0) {
  console.error(`Design rules check FAILED (${errors.length} issues):`);
  for (const e of errors.slice(0, 30)) console.error(`  - ${e}`);
  process.exit(1);
}
console.log('Design rules check: PASS (0 hex colors, 0 banned patterns)');
