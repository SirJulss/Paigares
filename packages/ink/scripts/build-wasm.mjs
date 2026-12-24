// Builds crates/ink/wasm (paigares-ink-wasm) for wasm32 and writes two files to packages/ink/wasm/:
// - paigares_ink.wasm, the module;
// - paigares_ink.wasm.js, the same bytes as a string in an ES module (byte-module.mjs). The engine
//   imports this one: the app's CSP has no `connect-src 'self'`, so a `fetch` of the .wasm is
//   refused, while a script from 'self' and `'wasm-unsafe-eval'` are allowed.
// Part of `pnpm run build` and of the UI build (`pnpm --filter @paigares/ui build`, which `tauri
// build` runs as its beforeBuildCommand); `pnpm run test` and the bench run it first. Both files
// are build products and are not committed (wasm/paigares_ink.wasm.d.ts is, so tsc needs no build).
//
// Needs: cargo with the pinned toolchain and the target wasm32-unknown-unknown (both come from
// rust-toolchain.toml). No wasm-bindgen, no wasm-pack, no network: the crate has plain exports.
//
// The profile is `wasm-release` from the root Cargo.toml (size-optimised: opt-level "z", fat LTO,
// one codegen unit, stripped). PAIGARES_WASM_PROFILE=dev builds without optimisation (faster to
// build, several times slower to run; never for measurements). CARGO_TARGET_DIR is respected.

import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { byteModule } from './byte-module.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..', '..', '..');
const out = join(here, '..', 'wasm', 'paigares_ink.wasm');
const profile = process.env['PAIGARES_WASM_PROFILE'] === 'dev' ? 'dev' : 'wasm-release';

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
];
// No symbol names in the shipped module: a third of its size (wasm-release strips already).
if (profile === 'dev') args.push('--config', 'profile.dev.strip=true');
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

const bytes = readFileSync(built);
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, bytes);
writeFileSync(
  `${out}.js`,
  byteModule(bytes, 'scripts/build-wasm.mjs from crates/ink/wasm'),
  'utf8',
);

console.log(`build-wasm: ${out} (${bytes.length} bytes, ${profile}) and ${out}.js`);
