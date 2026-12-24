import { describe, expect, it } from 'vitest';
import type { PaintJob } from './protocol';
import { takeNext } from './queue';

const job = (key: string, rank?: number): PaintJob => ({
  key,
  x: 0,
  y: 0,
  scale: 1,
  w: 512,
  h: 512,
  ...(rank === undefined ? {} : { rank }),
});

describe('the order of the jobs', () => {
  it('is the lowest rank first, and the oldest within a rank', () => {
    const jobs = new Map(
      [
        job('coarse', 2),
        job('near a', 1),
        job('screen a'),
        job('near b', 1),
        job('screen b', 0),
      ].map((j) => [j.key, j]),
    );
    const order: string[] = [];
    for (let next = takeNext(jobs); next; next = takeNext(jobs)) order.push(next.key);
    expect(order).toEqual(['screen a', 'screen b', 'near a', 'near b', 'coarse']);
    expect(jobs.size).toBe(0);
  });

  it('lets a waiting job move up when it comes again with a lower rank', () => {
    const jobs = new Map([job('a', 1), job('b', 1)].map((j) => [j.key, j]));
    jobs.set('b', job('b', 0));
    expect(takeNext(jobs)?.key).toBe('b');
  });
});
