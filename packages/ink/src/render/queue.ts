// What both renderers share about their jobs: which one is next, and the canvas they paint on.

import type { Ctx2D } from './paper';
import type { PaintJob } from './protocol';

/** Takes the next job from the waiting ones: the lowest rank, and in it the oldest. */
export function takeNext(jobs: Map<string, PaintJob>): PaintJob | undefined {
  let next: PaintJob | undefined;
  for (const job of jobs.values()) {
    if (!next || (job.rank ?? 0) < (next.rank ?? 0)) next = job;
    if ((next.rank ?? 0) === 0) break;
  }
  if (next) jobs.delete(next.key);
  return next;
}

/**
 * The context for painting a tile. WebKit gets a canvas in main memory: WebKitGTK 2.52 took 15
 * to 60 ms to hand over a tile from its default canvas, where the drawing waits until then, and
 * 4 ms altogether from this one (24 December 2026). Chromium is as fast with its own choice.
 */
export function tileContext(canvas: OffscreenCanvas | HTMLCanvasElement): Ctx2D | null {
  const agent = typeof navigator === 'undefined' ? '' : navigator.userAgent;
  const webkit = agent.includes('AppleWebKit') && !/Chrom(e|ium)\//.test(agent);
  return canvas.getContext('2d', { willReadFrequently: webkit }) as Ctx2D | null;
}
