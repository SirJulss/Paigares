// Records what a revision's pen helper source does in the simulated world
// (src/input/sim/world.ts) and writes it to src/input/sim/base.json, the outcomes the grid test
// holds the current code against.
//
//   node packages/ink/scripts/record-pen-sim-base.mjs [revision]
//
// Without a revision it records the one base.json names again: do that after the grid or the
// world changed. The revision's input sources are copied to a directory beside the test for
// the run and removed afterwards.

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const pkg = join(dirname(fileURLToPath(import.meta.url)), '..');
const sim = join(pkg, 'src/input/sim');
const fixture = join(sim, 'base.json');
const named = existsSync(fixture) ? JSON.parse(readFileSync(fixture, 'utf8')).revision : undefined;
const wanted = process.argv[2] ?? named;
if (!wanted) throw new Error('usage: record-pen-sim-base.mjs <revision>');

const git = (...args) => execFileSync('git', args, { cwd: pkg, encoding: 'utf8' });
const revision = git('rev-parse', `${wanted}^{commit}`).trim();
const files = [
  'units.ts',
  'input/linux-helper.ts',
  'input/pointer.ts',
  'input/controller.ts',
  'input/source.ts',
];
const copy = join(sim, `base-${revision.slice(0, 12)}`);
try {
  for (const file of files) {
    mkdirSync(dirname(join(copy, file)), { recursive: true });
    writeFileSync(join(copy, file), git('show', `${revision}:packages/ink/src/${file}`));
  }
  execFileSync('pnpm', ['exec', 'vitest', 'run', 'src/input/sim/grid.test.ts'], {
    cwd: pkg,
    stdio: 'inherit',
    env: { ...process.env, PEN_SIM_RECORD: copy, PEN_SIM_REVISION: revision },
  });
} finally {
  rmSync(copy, { recursive: true, force: true });
}
console.log(`recorded ${revision} in ${fixture}`);
