// Native and wasm32 give identical output: the digest of the core's self test in this WASM
// build equals the values the native build is held to (crates/ink/tests/determinism.rs).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { wasmBytes } from './bytes';
import { InkCore } from './core';

const golden = fileURLToPath(
  new URL('../../../../crates/ink/tests/golden/pipeline-digests.txt', import.meta.url),
);

describe('wasm32 against the native golden file', () => {
  it('produces the digests of crates/ink/tests/golden/pipeline-digests.txt', async () => {
    const core = await InkCore.load(await wasmBytes());
    const lines = readFileSync(golden, 'utf8')
      .split('\n')
      .filter((line) => line !== '' && !line.startsWith('#'));
    expect(lines.length).toBeGreaterThanOrEqual(4);
    for (const line of lines) {
      const [seed, rounds, digest] = line.split(' ');
      const got = core.selftest(Number(seed), Number(rounds)).toString(16).padStart(16, '0');
      expect(`${seed} ${rounds} ${got}`).toBe(`${seed} ${rounds} ${digest}`);
    }
  }, 60_000);
});
