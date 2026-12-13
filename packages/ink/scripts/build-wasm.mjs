// Builds crates/ink/wasm (paigares-ink-wasm) for wasm32 and copies the module to
// packages/ink/wasm/paigares_ink.wasm, where the engine loads it from. Part of `pnpm run build`;
// `pnpm run test` and the bench run it first. The .wasm is a build product and is not committed.
//
// Needs: cargo with the pinned toolchain and the target wasm32-unknown-unknown (both come from
// rust-toolchain.toml). No wasm-bindgen, no wasm-pack, no network: the crate has plain exports.
//
// PAIGARES_WASM_PROFILE=dev builds without optimisation (faster to build, several times slower to
// run; never for measurements). CARGO_TARGET_DIR is respected.

import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..', '..', '..');
const out = join(here, '..', 'wasm', 'paigares_ink.wasm');
const profile = process.env['PAIGARES_WASM_PROFILE'] === 'dev' ? 'dev' : 'release';

const args = [
  'build',
  '--package',
  'paigares-ink-wasm',
  '--lib',
  '--target',
  'wasm32-unknown-unknown',
  '--profile',
  profile,
  '--message-format=json-render-diagnostics',
  // No symbol names in the shipped module: a third of its size.
  '--config',
  `profile.${profile}.strip=true`,
];
if (process.env['CI']) args.push('--locked');

const run = spawnSync('cargo', args, {
  cwd: root,
  encoding: 'utf8',
  maxBuffer: 64 * 1024 * 1024,
  stdio: ['ignore', 'pipe', 'inherit'],
});
if (run.error) {
  console.error(`build-wasm: cannot run cargo (${run.error.message}).`);
  console.error('Install Rust with rustup; rust-toolchain.toml selects the toolchain and target.');
  process.exit(1);
}
if (run.status !== 0) process.exit(run.status ?? 1);

let built;
for (const line of run.stdout.split('\n')) {
  if (!line.startsWith('{')) continue;
  const message = JSON.parse(line);
  if (message.reason !== 'compiler-artifact' || message.target?.name !== 'paigares_ink_wasm') {
    continue;
  }
  built = message.filenames?.find((name) => name.endsWith('.wasm')) ?? built;
}
if (!built) {
  console.error('build-wasm: cargo reported no .wasm for paigares-ink-wasm.');
  process.exit(1);
}

mkdirSync(dirname(out), { recursive: true });
copyFileSync(built, out);
console.log(`build-wasm: ${out} (${statSync(out).size} bytes, ${profile})`);
