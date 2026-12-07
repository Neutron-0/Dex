import { build } from 'esbuild';
import { execFileSync } from 'node:child_process';
import { rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const outfile = join(tmpdir(), `dex-frontend-${process.pid}.test.mjs`);

try {
  await build({
    entryPoints: ['scripts/frontend.test.mts'],
    bundle: true,
    platform: 'node',
    format: 'esm',
    outfile,
  });

  execFileSync(process.execPath, ['--test', outfile], { stdio: 'inherit' });
} finally {
  rmSync(outfile, { force: true });
}
