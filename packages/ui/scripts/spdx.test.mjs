import { describe, expect, it } from 'vitest';
import { satisfies } from './spdx.mjs';

const allowed = new Set(['MIT', 'Apache-2.0', 'OFL-1.1']);

describe('satisfies', () => {
  it('accepts a single allowed licence and rejects others', () => {
    expect(satisfies('MIT', allowed)).toBe(true);
    expect(satisfies('GPL-3.0-only', allowed)).toBe(false);
  });

  it('needs one side of OR and both sides of AND', () => {
    expect(satisfies('CC0-1.0 OR MIT-0 OR Apache-2.0', allowed)).toBe(true);
    expect(satisfies('MIT AND OFL-1.1', allowed)).toBe(true);
    expect(satisfies('MIT AND Unicode-3.0', allowed)).toBe(false);
  });

  // Regression: the first gate stripped the parentheses, so the AND bound to Apache-2.0 alone and
  // MIT on the left let the whole expression pass.
  it('keeps the grouping of parentheses', () => {
    expect(satisfies('(MIT OR Apache-2.0) AND Unicode-3.0', allowed)).toBe(false);
    expect(satisfies('(MIT OR Apache-2.0) AND OFL-1.1', allowed)).toBe(true);
  });

  it('binds AND tighter than OR', () => {
    expect(satisfies('Unicode-3.0 AND MIT OR Apache-2.0', allowed)).toBe(true);
    expect(satisfies('Unicode-3.0 AND (MIT OR Apache-2.0)', allowed)).toBe(false);
  });

  it('reads an exception as the licence it extends, and X+ as X', () => {
    expect(satisfies('Apache-2.0 WITH LLVM-exception', allowed)).toBe(true);
    expect(satisfies('GPL-2.0-only WITH Classpath-exception-2.0', allowed)).toBe(false);
    expect(satisfies('MIT+', allowed)).toBe(true);
  });

  it('rejects text that is not an expression', () => {
    expect(() => satisfies('SEE LICENSE IN LICENSE.md', allowed)).toThrow(SyntaxError);
    expect(() => satisfies('(MIT OR Apache-2.0', allowed)).toThrow(SyntaxError);
    expect(() => satisfies('', allowed)).toThrow(SyntaxError);
  });
});
