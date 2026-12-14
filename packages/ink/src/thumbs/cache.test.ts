import { describe, expect, it } from 'vitest';
import {
  DEFAULT_CACHE_BYTES,
  DEFAULT_CACHE_ENTRIES,
  ThumbCache,
  WIDTH_BUCKETS,
  bitmapBytes,
  bucketOf,
  keyOf,
  slotOf,
  type CacheBitmap,
} from './cache';
import type { ThumbKey } from './types';

interface Fake extends CacheBitmap {
  name: string;
  closed: number;
}

function bitmap(name: string, width = 160, height = 226): Fake {
  return {
    name,
    width,
    height,
    closed: 0,
    close() {
      this.closed += 1;
    },
  };
}

function key(page: string, over: Partial<ThumbKey> = {}): ThumbKey {
  return { page, rev: 1, width: 320, tone: 'light', pattern: 'grid', format: 'a4', ...over };
}

describe('bucketOf', () => {
  it('rounds a width in device px up to the next bucket', () => {
    expect(WIDTH_BUCKETS).toEqual([160, 240, 320, 400, 480, 640]);
    expect(bucketOf(1)).toBe(160);
    expect(bucketOf(160)).toBe(160);
    expect(bucketOf(160.4)).toBe(240);
    expect(bucketOf(161)).toBe(240);
    expect(bucketOf(240)).toBe(240);
    expect(bucketOf(319.5)).toBe(320);
    expect(bucketOf(320)).toBe(320);
    expect(bucketOf(321)).toBe(400);
    expect(bucketOf(480)).toBe(480);
    expect(bucketOf(481)).toBe(640);
    expect(bucketOf(640)).toBe(640);
  });

  it('paints wider requests at 640 and nonsense at 160', () => {
    expect(bucketOf(641)).toBe(640);
    expect(bucketOf(4000)).toBe(640);
    expect(bucketOf(Infinity)).toBe(640);
    expect(bucketOf(0)).toBe(160);
    expect(bucketOf(-20)).toBe(160);
    expect(bucketOf(NaN)).toBe(160);
  });

  it('keeps a width that is a bucket except for float noise in that bucket', () => {
    expect(160 * 1.5).toBe(240);
    expect(bucketOf(106.66666666666667 * 1.5 * 1.5)).toBe(240);
    expect(bucketOf(240.00000000000003)).toBe(240);
    expect(bucketOf(320 * 1.0000000001)).toBe(320);
  });
});

describe('keys', () => {
  it('differ in every part of the key', () => {
    const base = key('p1');
    const others: ThumbKey[] = [
      key('p2'),
      key('p1', { rev: 2 }),
      key('p1', { width: 240 }),
      key('p1', { tone: 'dark' }),
      key('p1', { pattern: 'lined' }),
      key('p1', { format: 'endless' }),
    ];
    const all = new Set([keyOf(base), ...others.map(keyOf)]);
    expect(all.size).toBe(7);
    expect(keyOf(key('p1'))).toBe(keyOf(base));
  });

  it('share a slot when only the rev differs', () => {
    expect(slotOf(key('p1', { rev: 9 }))).toBe(slotOf(key('p1')));
    expect(slotOf(key('p1', { tone: 'dark' }))).not.toBe(slotOf(key('p1')));
    expect(slotOf(key('p1', { pattern: 'dotted' }))).not.toBe(slotOf(key('p1')));
    expect(slotOf(key('p1', { format: 'endless' }))).not.toBe(slotOf(key('p1')));
    expect(slotOf(key('p1', { width: 640 }))).not.toBe(slotOf(key('p1')));
  });
});

describe('ThumbCache', () => {
  it('defaults to 64 bitmaps and 32 MiB', () => {
    expect(DEFAULT_CACHE_ENTRIES).toBe(64);
    expect(DEFAULT_CACHE_BYTES).toBe(32 * 1024 * 1024);
    const cache = new ThumbCache<Fake>();
    const made: Fake[] = [];
    for (let i = 0; i < 70; i++) {
      const b = bitmap(`b${i}`);
      made.push(b);
      cache.put(key(`p${i}`), b);
    }
    expect(cache.entries).toBe(64);
    expect(made.slice(0, 6).every((b) => b.closed === 1)).toBe(true);
    expect(made.slice(6).every((b) => b.closed === 0)).toBe(true);
  });

  it('returns what it stored and counts four bytes per pixel', () => {
    const cache = new ThumbCache<Fake>();
    const a = bitmap('a', 320, 453);
    expect(cache.put(key('p1'), a)).toBe(a);
    expect(cache.get(key('p1'))).toBe(a);
    expect(cache.get(key('p2'))).toBeUndefined();
    expect(cache.get(key('p1', { tone: 'dark' }))).toBeUndefined();
    expect(cache.get(key('p1', { pattern: 'blank' }))).toBeUndefined();
    expect(cache.get(key('p1', { format: 'endless' }))).toBeUndefined();
    expect(cache.get(key('p1', { width: 400 }))).toBeUndefined();
    expect(cache.entries).toBe(1);
    expect(cache.bytes).toBe(320 * 453 * 4);
    expect(bitmapBytes(a)).toBe(579_840);
  });

  it('misses for a newer rev and answers an older request with the newer bitmap', () => {
    const cache = new ThumbCache<Fake>();
    const a = bitmap('rev 5');
    cache.put(key('p1', { rev: 5 }), a);
    expect(cache.get(key('p1', { rev: 6 }))).toBeUndefined();
    expect(cache.get(key('p1', { rev: 5 }))).toBe(a);
    expect(cache.get(key('p1', { rev: 4 }))).toBe(a);
  });

  it('keeps one bitmap per slot: a newer rev replaces and closes the older', () => {
    const cache = new ThumbCache<Fake>();
    const old = bitmap('rev 5');
    const next = bitmap('rev 6');
    cache.put(key('p1', { rev: 5 }), old);
    expect(cache.put(key('p1', { rev: 6 }), next)).toBe(next);
    expect(old.closed).toBe(1);
    expect(next.closed).toBe(0);
    expect(cache.entries).toBe(1);
    expect(cache.bytes).toBe(bitmapBytes(next));
  });

  it('never stores an older rev over a newer one', () => {
    const cache = new ThumbCache<Fake>();
    const next = bitmap('rev 6');
    const late = bitmap('rev 5');
    cache.put(key('p1', { rev: 6 }), next);
    expect(cache.put(key('p1', { rev: 5 }), late)).toBe(next);
    expect(late.closed).toBe(1);
    expect(next.closed).toBe(0);
    expect(cache.get(key('p1', { rev: 6 }))).toBe(next);
    expect(cache.entries).toBe(1);
  });

  it('does not close a bitmap that is stored again under its own slot', () => {
    const cache = new ThumbCache<Fake>();
    const a = bitmap('a');
    cache.put(key('p1'), a);
    cache.put(key('p1'), a);
    expect(a.closed).toBe(0);
    expect(cache.entries).toBe(1);
    expect(cache.bytes).toBe(bitmapBytes(a));
  });

  it('evicts the least recently used entry beyond the entry limit and closes it', () => {
    const cache = new ThumbCache<Fake>({ entries: 2 });
    const a = bitmap('a');
    const b = bitmap('b');
    const c = bitmap('c');
    cache.put(key('p1'), a);
    cache.put(key('p2'), b);
    // Reading `a` makes `b` the least recently used.
    expect(cache.get(key('p1'))).toBe(a);
    cache.put(key('p3'), c);
    expect(cache.entries).toBe(2);
    expect(b.closed).toBe(1);
    expect(a.closed).toBe(0);
    expect(cache.get(key('p2'))).toBeUndefined();
    expect(cache.get(key('p1'))).toBe(a);
    expect(cache.get(key('p3'))).toBe(c);
  });

  it('evicts by bytes, oldest first, until the limit holds', () => {
    const one = bitmapBytes(bitmap('x'));
    const cache = new ThumbCache<Fake>({ bytes: one * 3 });
    const made = ['a', 'b', 'c'].map((name) => bitmap(name));
    made.forEach((b, i) => cache.put(key(`p${i}`), b));
    expect(cache.bytes).toBe(one * 3);
    // Twice the size: two of the old ones have to go.
    const big = bitmap('big', 320, 226);
    cache.put(key('big'), big);
    expect(made.map((b) => b.closed)).toEqual([1, 1, 0]);
    expect(big.closed).toBe(0);
    expect(cache.entries).toBe(2);
    expect(cache.bytes).toBe(one * 3);
    expect(cache.bytes).toBeLessThanOrEqual(one * 3);
  });

  it('keeps the newest entry even when it alone is over the byte limit', () => {
    const cache = new ThumbCache<Fake>({ bytes: 100 });
    const a = bitmap('a');
    const b = bitmap('b');
    cache.put(key('p1'), a);
    expect(a.closed).toBe(0);
    expect(cache.get(key('p1'))).toBe(a);
    cache.put(key('p2'), b);
    expect(a.closed).toBe(1);
    expect(b.closed).toBe(0);
    expect(cache.entries).toBe(1);
  });

  it('forgets the bitmaps of a page older than a rev, or all of them', () => {
    const cache = new ThumbCache<Fake>();
    const small = bitmap('p1 at 160');
    const large = bitmap('p1 at 320');
    const dark = bitmap('p1 dark');
    const other = bitmap('p2');
    cache.put(key('p1', { rev: 3, width: 160 }), small);
    cache.put(key('p1', { rev: 5, width: 320 }), large);
    cache.put(key('p1', { rev: 4, tone: 'dark' }), dark);
    cache.put(key('p2', { rev: 1 }), other);

    cache.invalidate('p1', 5);
    expect([small.closed, large.closed, dark.closed, other.closed]).toEqual([1, 0, 1, 0]);
    expect(cache.entries).toBe(2);
    expect(cache.bytes).toBe(bitmapBytes(large) + bitmapBytes(other));

    cache.invalidate('p1');
    expect(large.closed).toBe(1);
    expect(other.closed).toBe(0);
    expect(cache.entries).toBe(1);
  });

  it('closes everything when cleared', () => {
    const cache = new ThumbCache<Fake>();
    const made = ['a', 'b', 'c'].map((name) => bitmap(name));
    made.forEach((b, i) => cache.put(key(`p${i}`), b));
    cache.clear();
    expect(made.map((b) => b.closed)).toEqual([1, 1, 1]);
    expect(cache.entries).toBe(0);
    expect(cache.bytes).toBe(0);
  });
});
