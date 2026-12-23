// A slide that took the window down is left out after the second time (security review of
// 23 December 2026).

import { beforeEach, describe, expect, it } from 'vitest';
import { DrawGuard } from './draw-guard';

const HOUR = 60 * 60 * 1000;

/** The browser's storage, which outlives the window. */
function storage() {
  const all = new Map<string, string>();
  return {
    all,
    getItem: (k: string) => all.get(k) ?? null,
    setItem: (k: string, v: string) => void all.set(k, v),
    removeItem: (k: string) => void all.delete(k),
  } as unknown as Storage & { all: Map<string, string> };
}

describe('a slide that takes the window down', () => {
  let kept: ReturnType<typeof storage>;
  let now: number;
  /** A new window over the same storage. */
  const start = () =>
    new DrawGuard(
      () => kept,
      () => now,
    );

  beforeEach(() => {
    kept = storage();
    now = 1_800_000_000_000;
  });

  it('is drawn again after the first time and left out after the second', () => {
    expect(start().begin('deck#3')).toBe(true);
    // The window died; the next one tries once more.
    expect(start().begin('deck#3')).toBe(true);
    const third = start();
    expect(third.begin('deck#3')).toBe(false);
    expect(third.begin('deck#4')).toBe(true);
  });

  it('is tried again a day later', () => {
    start().begin('deck#3');
    start().begin('deck#3');
    now += 23 * HOUR;
    expect(start().begin('deck#3')).toBe(false);
    now += 2 * HOUR;
    expect(start().begin('deck#3')).toBe(true);
  });

  it('is forgotten once it was drawn', () => {
    start().begin('deck#3');
    const guard = start();
    guard.begin('deck#3');
    guard.end('deck#3');
    expect(kept.all.size).toBe(0);
    expect(start().begin('deck#3')).toBe(true);
    expect(start().begin('deck#3')).toBe(true);
  });

  it('is not blamed when the window closes in the ordinary way', () => {
    for (let i = 0; i < 4; i += 1) {
      const guard = start();
      expect(guard.begin('deck#3')).toBe(true);
      guard.leave();
    }
  });

  it('counts once while the editor and a preview draw it at the same time', () => {
    const guard = start();
    expect(guard.begin('deck#3')).toBe(true);
    expect(guard.begin('deck#3')).toBe(true);
    expect(guard.begin('deck#3')).toBe(true);
    guard.end('deck#3');
    guard.end('deck#3');
    expect(kept.all.size).toBe(1);
    guard.end('deck#3');
    expect(kept.all.size).toBe(0);
  });

  it('is drawn all the same without storage', () => {
    const none = new DrawGuard(() => undefined);
    const broken = new DrawGuard(() => {
      throw new Error('denied');
    });
    for (const guard of [none, broken]) {
      expect(guard.begin('deck#3')).toBe(true);
      guard.end('deck#3');
      guard.leave();
    }
  });
});
