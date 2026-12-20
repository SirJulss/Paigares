// Runs the segmentation golden built for wasm32 and compares it with the native one
// (crates/geom/tests/golden/segment-digests.txt).
//
//   cargo build --locked --release --target wasm32-unknown-unknown -p paigares-geom-golden
//   node crates/geom/golden/check.mjs target/wasm32-unknown-unknown/release/paigares_geom_golden.wasm
import { readFileSync } from 'node:fs';

const wasm = process.argv[2];
if (!wasm) {
  console.error('usage: node check.mjs <paigares_geom_golden.wasm>');
  process.exit(2);
}
const { instance } = await WebAssembly.instantiate(readFileSync(wasm), {});
const golden = readFileSync(new URL('../tests/golden/segment-digests.txt', import.meta.url), 'utf8');
let failed = 0;
for (const line of golden.trim().split('\n')) {
  const [seed, want] = line.split(' ');
  const got = BigInt.asUintN(64, instance.exports.pg_geom_digest(Number(seed))).toString(16).padStart(16, '0');
  if (got !== want) {
    console.error(`seed ${seed}: wasm32 ${got}, native ${want}`);
    failed++;
  }
}
if (failed) process.exit(1);
console.log('wasm32 cuts the same blocks as native.');
