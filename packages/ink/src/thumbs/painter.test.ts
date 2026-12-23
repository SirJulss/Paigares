// The painter against a fake worker: what it sends through the renderer protocol, its queue,
// its cache keys and its limits. Node has no canvas; real pixels are compared in the bench
// (bench/thumbs.spec.ts).

import { IdGenerator, encodeInkBatch, type InkRecord, type Paper } from '@paigares/api';
import { encodeSyntheticStroke } from '@paigares/api/mock';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FromRenderer, PaintJob, ToRenderer } from '../render/protocol';
import { themeOf } from '../render/theme';
import { A4_HEIGHT } from '../units';
import { wasmBytes } from '../wasm/bytes';
import { createThumbnailPainter } from './painter';
import type { ThumbPage, ThumbnailPainter, ThumbnailPainterOptions } from './types';

interface FakeBitmap {
  width: number;
  height: number;
  closed: number;
  /** The paint job this stands for, and the theme and strokes the worker had then. */
  job: PaintJob;
  paper: string;
  strokes: number;
  close(): void;
}

/** A worker that speaks the renderer protocol without painting. */
class FakeWorker {
  onmessage: ((event: { data: FromRenderer }) => void) | null = null;
  onerror: ((event: { message: string }) => void) | null = null;
  readonly messages: ToRenderer[] = [];
  readonly bitmaps: FakeBitmap[] = [];
  /** Jobs waiting for `finish()` when `auto` is off. */
  readonly pending: PaintJob[] = [];
  auto = true;
  terminated = false;
  #paper = '';
  #strokes = new Map<number, number>();

  postMessage(message: ToRenderer): void {
    this.messages.push(message);
    switch (message.type) {
      case 'init':
        queueMicrotask(() => this.onmessage?.({ data: { type: 'ready' } }));
        break;
      case 'theme':
        this.#paper = message.theme.paper;
        break;
      case 'strokes':
        this.#strokes.set(message.page, message.put.length);
        break;
      case 'drop':
        this.#strokes.delete(message.page);
        break;
      case 'paint':
        for (const job of message.jobs) {
          this.pending.push(job);
          if (this.auto) queueMicrotask(() => this.finish());
        }
        break;
      default:
        break;
    }
  }

  /** Answers the oldest waiting job. */
  finish(): void {
    const job = this.pending.shift();
    if (!job) return;
    const bitmap: FakeBitmap = {
      width: job.w,
      height: job.h,
      closed: 0,
      job,
      paper: this.#paper,
      strokes: this.#strokes.get(job.page ?? -1) ?? 0,
      close() {
        this.closed += 1;
      },
    };
    this.bitmaps.push(bitmap);
    this.onmessage?.({
      data: { type: 'painted', key: job.key, rev: 0, image: bitmap as unknown as ImageBitmap },
    });
  }

  terminate(): void {
    this.terminated = true;
  }

  of<T extends ToRenderer['type']>(type: T): Extract<ToRenderer, { type: T }>[] {
    return this.messages.filter((m): m is Extract<ToRenderer, { type: T }> => m.type === type);
  }
}

const ids = new IdGenerator();
const grid: Paper = { pattern: 'grid', format: 'a4' };
const themes = { light: themeOf('light'), dark: themeOf('dark') };
const wasm = await wasmBytes();

function line(y: number): Uint8Array {
  return encodeSyntheticStroke({
    tool: 'fountain',
    colour: 1,
    width: 200,
    t0: 1_765_000_000_000,
    dur: 100,
    points: Array.from({ length: 11 }, (_, i) => [100 + i * 5, y] as const),
  });
}

function records(n: number): InkRecord[] {
  return Array.from({ length: n }, (_, i) => ({ id: ids.next(), stroke: line(100 + i * 20) }));
}

function pageOf(strokes: number, rev = 1, paper: Paper = grid): ThumbPage {
  return { id: ids.next(), rev, strokes, paper };
}

function batchOf(page: ThumbPage, rev = page.rev, n = page.strokes): Uint8Array {
  return encodeInkBatch({ page: page.id, rev, records: records(n) });
}

let open: ThumbnailPainter[] = [];

function setup(options: Partial<ThumbnailPainterOptions> = {}): {
  painter: ThumbnailPainter;
  worker: FakeWorker;
  started: () => number;
} {
  const worker = new FakeWorker();
  let started = 0;
  const painter = createThumbnailPainter({
    themes,
    wasm,
    renderer: () => {
      started += 1;
      return worker as unknown as Worker;
    },
    ...options,
  });
  open.push(painter);
  return { painter, worker, started: () => started };
}

/** Lets the painter's promises and the fake worker's answers run. */
async function turns(n = 20): Promise<void> {
  for (let i = 0; i < n; i++) await new Promise<void>((resolve) => setImmediate(resolve));
}

/** Waits, without a timer, until the fake worker holds `n` jobs it has not answered. */
async function pending(worker: FakeWorker, n = 1): Promise<void> {
  for (let i = 0; i < 100_000 && worker.pending.length < n; i++) {
    await new Promise<void>((resolve) => setImmediate(resolve));
  }
  expect(worker.pending).toHaveLength(n);
}

afterEach(() => {
  for (const painter of open) painter.dispose();
  open = [];
  vi.restoreAllMocks();
});

describe('createThumbnailPainter', () => {
  it('paints a page through the renderer protocol and drops it again', async () => {
    const { painter, worker, started } = setup();
    expect(started()).toBe(0);
    const page = pageOf(3, 7);
    const bitmap = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 2 });

    expect(started()).toBe(1);
    expect(worker.messages.map((m) => m.type)).toEqual([
      'init',
      'theme',
      'layout',
      'strokes',
      'paint',
      'drop',
    ]);
    expect(worker.of('theme')[0]?.theme).toEqual(themes.light);
    const layout = worker.of('layout')[0];
    expect(layout?.paper).toEqual(grid);
    expect(layout?.pages).toHaveLength(1);
    expect(layout?.pages[0]).toMatchObject({ top: 0, height: A4_HEIGHT });
    const handle = layout?.pages[0]?.page;

    const strokes = worker.of('strokes')[0];
    expect(strokes?.page).toBe(handle);
    expect(strokes?.put).toHaveLength(3);
    expect(new Set(strokes?.put.map((s) => s.handle)).size).toBe(3);
    // The boxes are those of the core's page index: the line with half its width around it.
    const first = strokes?.put[0];
    expect(first?.bounds.x0).toBeGreaterThan(97.5);
    expect(first?.bounds.x0).toBeLessThan(99.5);
    expect(first?.bounds.x1).toBeGreaterThan(150.5);
    expect(first?.bounds.x1).toBeLessThan(152.5);
    expect(first?.bounds.y0).toBeLessThan(99.5);
    expect(first?.bounds.y1).toBeGreaterThan(100.5);
    expect(first?.bytes).toEqual(line(100));

    // 160 CSS px at DPR 2 is the 320 bucket; the height is A4 at that scale.
    expect(worker.of('paint')[0]?.jobs).toEqual([
      { key: `thumb:${handle}`, x: 0, y: 0, scale: 0.32, w: 320, h: 453, page: handle },
    ]);
    expect(worker.of('drop')[0]?.page).toBe(handle);
    // Every message that changes what the renderer shows carries a higher rev.
    const revs = [
      ...worker.of('theme'),
      ...worker.of('layout'),
      ...worker.of('strokes'),
      ...worker.of('drop'),
    ].map((m) => m.rev);
    expect([...revs].sort((a, b) => a - b)).toEqual(revs);
    expect(new Set(revs).size).toBe(revs.length);

    expect(bitmap).toBe(worker.bitmaps[0]);
    expect(painter.stats()).toEqual({
      painted: 1,
      hits: 0,
      queued: 0,
      entries: 1,
      bytes: 320 * 453 * 4,
    });
  });

  it('answers the same key from the cache without calling the ink source', async () => {
    const { painter, worker } = setup();
    const page = pageOf(2);
    const ink = vi.fn(() => Promise.resolve(batchOf(page)));
    const first = await painter.paint(page, ink, 160, 'light', { dpr: 2 });
    const sent = worker.messages.length;

    const again = await painter.paint(page, ink, 160, 'light', { dpr: 2 });
    // 300 CSS px at DPR 1 falls into the same bucket.
    const close = await painter.paint(page, ink, 300, 'light', { dpr: 1 });
    expect(again).toBe(first);
    expect(close).toBe(first);
    expect(painter.peek(page, 160, 'light', 2)).toBe(first);
    expect(ink).toHaveBeenCalledTimes(1);
    expect(worker.messages.length).toBe(sent);
    expect(painter.stats()).toMatchObject({ painted: 1, hits: 3, entries: 1 });
  });

  it('peeks synchronously: undefined before the paint, the bitmap after', async () => {
    const { painter } = setup();
    const page = pageOf(1);
    expect(painter.peek(page, 160, 'light', 1)).toBeUndefined();
    const bitmap = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    expect(painter.peek(page, 160, 'light', 1)).toBe(bitmap);
    expect(painter.peek(page, 160, 'dark', 1)).toBeUndefined();
    expect(painter.peek(page, 161, 'light', 1)).toBeUndefined();
  });

  it('paints a page without strokes as paper only and never calls the ink source', async () => {
    const { painter, worker } = setup();
    const page = pageOf(0, 4, { pattern: 'dotted', format: 'a4' });
    const ink = vi.fn(() => Promise.reject(new Error('never')));
    const bitmap = await painter.paint(page, ink, 160, 'dark', { dpr: 1 });
    expect(ink).not.toHaveBeenCalled();
    expect(worker.of('strokes')).toHaveLength(0);
    expect(worker.of('layout')[0]?.paper).toEqual({ pattern: 'dotted', format: 'a4' });
    expect(worker.of('theme')[0]?.theme).toEqual(themes.dark);
    expect((bitmap as unknown as FakeBitmap).strokes).toBe(0);
    expect(bitmap.width).toBe(160);
    expect(bitmap.height).toBe(226);
  });

  it('paints once per rev, width bucket, paper tone, pattern and format', async () => {
    const { painter, worker } = setup();
    const page = pageOf(1, 3);
    const ink = batchOf(page);
    const base = await painter.paint(page, ink, 160, 'light', { dpr: 1 });

    const dark = await painter.paint(page, ink, 160, 'dark', { dpr: 1 });
    const wide = await painter.paint(page, ink, 161, 'light', { dpr: 1 });
    const dense = await painter.paint(page, ink, 160, 'light', { dpr: 3 });
    const lined = await painter.paint(
      { ...page, paper: { pattern: 'lined', format: 'a4' } },
      ink,
      160,
      'light',
      { dpr: 1 },
    );
    const endless = await painter.paint(
      { ...page, paper: { pattern: 'grid', format: 'endless' } },
      ink,
      160,
      'light',
      { dpr: 1 },
    );
    const newer = { ...page, rev: 4 };
    const next = await painter.paint(newer, batchOf(newer, 4, 1), 160, 'light', { dpr: 1 });

    const all = [base, dark, wide, dense, lined, endless, next];
    expect(new Set(all).size).toBe(7);
    expect(painter.stats().painted).toBe(7);
    expect(worker.of('paint').map((m) => m.jobs[0]?.w)).toEqual([
      160, 160, 240, 480, 160, 160, 160,
    ]);
    // The theme goes to the worker only when the tone changes.
    expect(worker.of('theme').map((m) => m.theme.tone)).toEqual(['light', 'dark', 'light']);
    expect(worker.of('layout').map((m) => `${m.paper.pattern} ${m.paper.format}`)).toEqual([
      'grid a4',
      'grid a4',
      'grid a4',
      'grid a4',
      'lined a4',
      'grid endless',
      'grid a4',
    ]);
    // The newer rev took the slot of the older one, whose bitmap is closed.
    expect((base as unknown as FakeBitmap).closed).toBe(1);
    expect(painter.stats().entries).toBe(6);
    expect(painter.peek(page, 160, 'light', 1)).toBe(next);
  });

  it('answers a request that lags behind with the newer picture', async () => {
    const { painter } = setup();
    const page = pageOf(1, 6);
    const newest = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    const ink = vi.fn(() => Promise.reject(new Error('never')));
    const older = await painter.paint({ ...page, rev: 5 }, ink, 160, 'light', { dpr: 1 });
    expect(older).toBe(newest);
    expect(ink).not.toHaveBeenCalled();
    expect(painter.stats()).toMatchObject({ painted: 1, hits: 1 });
  });

  it('files a thumbnail under the rev of the ink it shows', async () => {
    const { painter } = setup();
    // The page list said rev 5; the ink that came back was already rev 7.
    const page = pageOf(2, 5);
    const bitmap = await painter.paint(page, batchOf(page, 7), 160, 'light', { dpr: 1 });
    expect(painter.peek({ ...page, rev: 7 }, 160, 'light', 1)).toBe(bitmap);
    expect(painter.peek({ ...page, rev: 8 }, 160, 'light', 1)).toBeUndefined();

    // Ink older than the page list is shown, but a request for the newer rev paints again.
    const late = pageOf(2, 9);
    const stale = await painter.paint(late, batchOf(late, 8), 160, 'light', { dpr: 1 });
    expect(painter.peek(late, 160, 'light', 1)).toBeUndefined();
    expect(painter.peek({ ...late, rev: 8 }, 160, 'light', 1)).toBe(stale);
  });

  it('holds every paint until release', async () => {
    const { painter, worker, started } = setup({ hold: true });
    const page = pageOf(1);
    const ink = vi.fn(() => Promise.resolve(batchOf(page)));
    let done = false;
    const waiting = painter.paint(page, ink, 160, 'light', { dpr: 1 }).then((bitmap) => {
      done = true;
      return bitmap;
    });
    await turns();
    expect(done).toBe(false);
    expect(ink).not.toHaveBeenCalled();
    expect(started()).toBe(0);
    expect(worker.messages).toHaveLength(0);
    expect(painter.stats()).toMatchObject({ painted: 0, queued: 1 });

    painter.release();
    expect(await waiting).toBe(worker.bitmaps[0]);
    expect(painter.stats()).toMatchObject({ painted: 1, queued: 0 });
  });

  it('paints the lowest priority number first, equal ones in the order they came', async () => {
    const { painter } = setup();
    const order: string[] = [];
    const ask = (name: string, priority?: number) => {
      const page = pageOf(1);
      return painter
        .paint(page, batchOf(page), 160, 'light', {
          dpr: 1,
          ...(priority === undefined ? {} : { priority }),
        })
        .then(() => order.push(name));
    };
    // All in one turn, as a screen asks for its sheets.
    await Promise.all([ask('c', 2), ask('a', 0), ask('d', 2), ask('b', 1), ask('a2')]);
    expect(order).toEqual(['a', 'a2', 'b', 'c', 'd']);
  });

  it('replaces a waiting job by a newer call for the same page and bucket', async () => {
    const { painter, worker } = setup({ hold: true });
    const page = pageOf(1, 3);
    const newer: ThumbPage = { ...page, rev: 4, strokes: 2 };
    const oldInk = vi.fn(() => Promise.resolve(batchOf(page)));
    const newInk = vi.fn(() => Promise.resolve(batchOf(newer)));
    const first = painter.paint(page, oldInk, 160, 'light', { dpr: 1 });
    const second = painter.paint(newer, newInk, 160, 'light', { dpr: 1 });
    // A request that lags behind joins the waiting job and does not take it back to rev 3.
    const lagging = painter.paint(page, oldInk, 160, 'light', { dpr: 1 });
    expect(painter.stats().queued).toBe(1);

    painter.release();
    const [a, b, c] = await Promise.all([first, second, lagging]);
    expect(a).toBe(b);
    expect(c).toBe(b);
    expect(oldInk).not.toHaveBeenCalled();
    expect(newInk).toHaveBeenCalledTimes(1);
    expect(worker.of('paint')).toHaveLength(1);
    expect(worker.of('strokes')[0]?.put).toHaveLength(2);
    expect(painter.stats().painted).toBe(1);
  });

  it('joins a call for exactly what is being painted', async () => {
    const { painter, worker } = setup();
    worker.auto = false;
    const page = pageOf(1);
    const ink = vi.fn(() => Promise.resolve(batchOf(page)));
    const first = painter.paint(page, ink, 160, 'light', { dpr: 1 });
    await pending(worker);
    const second = painter.paint(page, ink, 160, 'light', { dpr: 1 });
    expect(painter.stats().queued).toBe(1);
    worker.finish();
    expect(await first).toBe(await second);
    expect(ink).toHaveBeenCalledTimes(1);
    expect(painter.stats().painted).toBe(1);
  });

  it('aborts a waiting job: AbortError, no ink call, nothing sent to the worker', async () => {
    const { painter, worker } = setup({ hold: true });
    const page = pageOf(1);
    const other = pageOf(1);
    const ink = vi.fn(() => Promise.resolve(batchOf(page)));
    const abort = new AbortController();
    const aborted = painter.paint(page, ink, 160, 'light', { dpr: 1, signal: abort.signal });
    const kept = painter.paint(other, batchOf(other), 160, 'light', { dpr: 1 });
    abort.abort();
    await expect(aborted).rejects.toMatchObject({ name: 'AbortError' });
    expect(painter.stats().queued).toBe(1);

    painter.release();
    await kept;
    expect(ink).not.toHaveBeenCalled();
    expect(worker.of('paint')).toHaveLength(1);
    expect(painter.stats()).toMatchObject({ painted: 1, entries: 1 });

    // A signal that is already aborted never queues.
    await expect(
      painter.paint(page, ink, 160, 'light', { dpr: 1, signal: abort.signal }),
    ).rejects.toMatchObject({ name: 'AbortError' });
    expect(painter.stats().queued).toBe(0);
  });

  it('keeps a job for its other callers when one of them aborts', async () => {
    const { painter } = setup({ hold: true });
    const page = pageOf(1);
    const abort = new AbortController();
    const gone = painter.paint(page, batchOf(page), 160, 'light', { dpr: 1, signal: abort.signal });
    const stays = painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    abort.abort();
    await expect(gone).rejects.toMatchObject({ name: 'AbortError' });
    painter.release();
    expect((await stays).width).toBe(160);
  });

  it('finishes and caches a job that is aborted while the worker paints it', async () => {
    const { painter, worker } = setup();
    worker.auto = false;
    const page = pageOf(1);
    const abort = new AbortController();
    const aborted = painter.paint(page, batchOf(page), 160, 'light', {
      dpr: 1,
      signal: abort.signal,
    });
    await pending(worker);
    abort.abort();
    await expect(aborted).rejects.toMatchObject({ name: 'AbortError' });
    worker.finish();
    await turns();
    expect(painter.peek(page, 160, 'light', 1)).toBe(worker.bitmaps[0]);
    expect(worker.bitmaps[0]?.closed).toBe(0);
    expect(painter.stats()).toMatchObject({ painted: 1, queued: 0, entries: 1 });
  });

  it('invalidate forgets older bitmaps of the page and aborts its waiting jobs', async () => {
    const { painter, worker } = setup();
    const page = pageOf(1, 3);
    const other = pageOf(1, 3);
    const old = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    const untouched = await painter.paint(other, batchOf(other), 160, 'light', { dpr: 1 });

    // A rev that is not newer than the cached one keeps it.
    painter.invalidate(page.id, 3);
    expect(painter.peek(page, 160, 'light', 1)).toBe(old);

    painter.invalidate(page.id, 4);
    expect((old as unknown as FakeBitmap).closed).toBe(1);
    expect(painter.peek(page, 160, 'light', 1)).toBeUndefined();
    expect(painter.peek(other, 160, 'light', 1)).toBe(untouched);

    // A waiting job of an older rev is aborted; one of the new rev stays.
    worker.auto = false;
    const blocker = pageOf(1);
    void painter.paint(blocker, batchOf(blocker), 160, 'light', { dpr: 1 });
    await pending(worker);
    const stale = painter.paint(page, batchOf(page), 240, 'light', { dpr: 1 });
    const newer = { ...page, rev: 5 };
    const fresh = painter.paint(newer, batchOf(newer), 160, 'light', { dpr: 1 });
    painter.invalidate(page.id, 5);
    await expect(stale).rejects.toMatchObject({ name: 'AbortError' });
    worker.auto = true;
    worker.finish();
    expect((await fresh).width).toBe(160);

    // Without a rev, everything of the page goes.
    painter.invalidate(page.id);
    expect(painter.peek(newer, 160, 'light', 1)).toBeUndefined();
    expect(painter.peek(other, 160, 'light', 1)).toBe(untouched);
  });

  it('throws away the result of a job that was invalidated while the worker painted it', async () => {
    const { painter, worker } = setup();
    worker.auto = false;
    const page = pageOf(1, 3);
    const running = painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    await pending(worker);
    painter.invalidate(page.id, 4);
    await expect(running).rejects.toMatchObject({ name: 'AbortError' });
    const newer = { ...page, rev: 4 };
    worker.auto = true;
    const fresh = painter.paint(newer, batchOf(newer), 160, 'light', { dpr: 1 });
    worker.finish();
    const bitmap = await fresh;
    expect(worker.bitmaps).toHaveLength(2);
    expect(worker.bitmaps[0]?.closed).toBe(1);
    expect(bitmap).toBe(worker.bitmaps[1]);
    expect(painter.stats().entries).toBe(1);
  });

  it('setThemes clears the cache and paints with the new colours', async () => {
    const { painter, worker } = setup();
    const page = pageOf(1);
    const old = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    const next = { light: { ...themes.light, paper: '#fafafa' }, dark: themes.dark };
    painter.setThemes(next);
    expect((old as unknown as FakeBitmap).closed).toBe(1);
    expect(painter.stats()).toMatchObject({ entries: 0, bytes: 0 });
    expect(painter.peek(page, 160, 'light', 1)).toBeUndefined();

    const repainted = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    expect(repainted).not.toBe(old);
    expect((repainted as unknown as FakeBitmap).paper).toBe('#fafafa');
    expect(worker.of('theme').map((m) => m.theme.paper)).toEqual([themes.light.paper, '#fafafa']);
  });

  it('paints a job again that was in the worker when the theme changed', async () => {
    const { painter, worker } = setup();
    worker.auto = false;
    const page = pageOf(1);
    const ink = vi.fn(() => Promise.resolve(batchOf(page)));
    const running = painter.paint(page, ink, 160, 'light', { dpr: 1 });
    await pending(worker);
    painter.setThemes({ light: { ...themes.light, paper: '#fafafa' }, dark: themes.dark });
    worker.auto = true;
    worker.finish();
    const bitmap = (await running) as unknown as FakeBitmap;
    expect(bitmap.paper).toBe('#fafafa');
    expect(worker.bitmaps).toHaveLength(2);
    expect(worker.bitmaps[0]?.closed).toBe(1);
    // The ink was loaded once; only the paint ran twice.
    expect(ink).toHaveBeenCalledTimes(1);
    expect(painter.stats()).toMatchObject({ painted: 2, entries: 1 });
  });

  it('keeps the cache inside its limits and closes what it evicts', async () => {
    const { painter, worker } = setup({ cache: { entries: 2 } });
    const pages = [pageOf(1), pageOf(1), pageOf(1)];
    for (const page of pages) await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    expect(painter.stats()).toMatchObject({ painted: 3, entries: 2, bytes: 2 * 160 * 226 * 4 });
    expect(worker.bitmaps.map((b) => b.closed)).toEqual([1, 0, 0]);
    expect(painter.peek(pages[0] as ThumbPage, 160, 'light', 1)).toBeUndefined();

    const tight = setup({ cache: { bytes: 160 * 226 * 4 + 1 } });
    for (const page of pages) {
      await tight.painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    }
    expect(tight.painter.stats()).toMatchObject({ entries: 1, bytes: 160 * 226 * 4 });
    expect(tight.worker.bitmaps.map((b) => b.closed)).toEqual([1, 1, 0]);
  });

  it('stays below 32 MiB and 64 bitmaps by default', async () => {
    const { painter, worker } = setup();
    // 20 pages at the largest bucket are 46 MiB of bitmaps.
    for (let i = 0; i < 20; i++) {
      const page = pageOf(0);
      await painter.paint(page, batchOf(page), 640, 'light', { dpr: 1 });
    }
    const stats = painter.stats();
    expect(stats.painted).toBe(20);
    expect(stats.bytes).toBeLessThanOrEqual(32 * 1024 * 1024);
    expect(stats.entries).toBe(Math.floor((32 * 1024 * 1024) / (640 * 905 * 4)));
    expect(worker.bitmaps.filter((b) => b.closed === 1)).toHaveLength(20 - stats.entries);
    // 70 small pages: the entry limit holds.
    for (let i = 0; i < 70; i++) {
      const page = pageOf(0);
      await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    }
    expect(painter.stats().entries).toBeLessThanOrEqual(64);
    expect(painter.stats().bytes).toBeLessThanOrEqual(32 * 1024 * 1024);
    expect(worker.bitmaps.filter((b) => b.closed === 0)).toHaveLength(painter.stats().entries);
  });

  it('rejects with an Error for a bad batch, a failed ink source and ink of another page', async () => {
    const { painter } = setup();
    const page = pageOf(1);
    await expect(
      painter.paint(page, new Uint8Array([1, 2, 3]), 160, 'light', { dpr: 1 }),
    ).rejects.toBeInstanceOf(Error);
    await expect(
      painter.paint(page, () => Promise.reject(new Error('ink.page failed')), 160, 'light', {
        dpr: 1,
      }),
    ).rejects.toThrow('ink.page failed');
    await expect(painter.paint(page, batchOf(pageOf(1)), 160, 'light', { dpr: 1 })).rejects.toThrow(
      'another page',
    );
    expect(painter.stats()).toMatchObject({ painted: 0, queued: 0, entries: 0 });

    // The painter goes on after a failure.
    const bitmap = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    expect(bitmap.width).toBe(160);
  });

  it('leaves out a stroke the core cannot decode, like the editor', async () => {
    const { painter, worker } = setup();
    const page = pageOf(3);
    const broken = encodeInkBatch({
      page: page.id,
      rev: 1,
      records: [
        { id: ids.next(), stroke: line(100) },
        { id: ids.next(), stroke: new Uint8Array([9, 9, 9, 9]) },
        { id: ids.next(), stroke: line(140) },
      ],
    });
    await painter.paint(page, broken, 160, 'light', { dpr: 1 });
    expect(worker.of('strokes')[0]?.put).toHaveLength(2);
  });

  it('computes the stroke boxes in slices without a timer and sends every stroke', async () => {
    const { painter, worker } = setup();
    const page = pageOf(25);
    const timeouts = vi.spyOn(globalThis, 'setTimeout');
    // A clock that jumps 5 ms per reading: every slice of 8 ms is over after two strokes.
    let clock = 0;
    const now = vi.spyOn(performance, 'now').mockImplementation(() => (clock += 5));
    const bitmap = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    expect(now.mock.calls.length).toBeGreaterThan(25);
    expect(timeouts).not.toHaveBeenCalled();
    expect(worker.of('strokes')[0]?.put.map((s) => s.handle)).toEqual(
      Array.from({ length: 25 }, (_, i) => i + 1),
    );
    expect((bitmap as unknown as FakeBitmap).strokes).toBe(25);
  });

  it('passes the transform and the style override of a record on', async () => {
    const { painter, worker } = setup();
    const page = pageOf(2);
    const batch = encodeInkBatch({
      page: page.id,
      rev: 1,
      records: [
        { id: ids.next(), stroke: line(100), xf: [1, 0, 0, 1, 200, 300] },
        {
          id: ids.next(),
          stroke: line(100),
          style: { colour: { code: 255, r: 10, g: 20, b: 30, tone: 1 }, width: 400 },
        },
      ],
    });
    await painter.paint(page, batch, 160, 'light', { dpr: 1 });
    const [moved, styled] = worker.of('strokes')[0]?.put ?? [];
    expect(moved?.xf).toEqual([1, 0, 0, 1, 200, 300]);
    expect(moved?.bounds.x0).toBeGreaterThan(297.5);
    expect(moved?.bounds.x0).toBeLessThan(299.5);
    expect(moved?.bounds.y0).toBeGreaterThan(397.5);
    expect(moved?.bounds.y1).toBeLessThan(402.5);
    expect(moved?.colour).toBeUndefined();
    expect(styled?.colour).toBe(255);
    expect(styled?.custom).toEqual([10, 20, 30, 1]);
    expect(styled?.width).toBe(400);
    // Twice the width: the box around the ink is twice as high.
    const height = (b: { y0: number; y1: number } | undefined) => (b ? b.y1 - b.y0 : 0);
    expect(height(styled?.bounds)).toBeCloseTo(2 * height(moved?.bounds), 3);
  });

  it('rejects the job when the worker fails and no document can take over', async () => {
    const { painter, worker } = setup();
    worker.auto = false;
    const page = pageOf(1);
    const running = painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    await pending(worker);
    worker.onmessage?.({ data: { type: 'failed', message: 'no 2d context on OffscreenCanvas' } });
    await expect(running).rejects.toThrow('no 2d context on OffscreenCanvas');
    expect(worker.terminated).toBe(true);
    expect(painter.stats().queued).toBe(0);
  });

  it('dispose aborts waiting jobs, closes the cache and terminates the worker', async () => {
    const { painter, worker } = setup();
    const cached = pageOf(1);
    const bitmap = await painter.paint(cached, batchOf(cached), 160, 'light', { dpr: 1 });
    worker.auto = false;
    const running = pageOf(1);
    const waiting = pageOf(1);
    const a = painter.paint(running, batchOf(running), 160, 'light', { dpr: 1 });
    const b = painter.paint(waiting, batchOf(waiting), 160, 'light', { dpr: 1 });
    await pending(worker);

    painter.dispose();
    await expect(a).rejects.toMatchObject({ name: 'AbortError' });
    await expect(b).rejects.toMatchObject({ name: 'AbortError' });
    await turns();
    expect((bitmap as unknown as FakeBitmap).closed).toBe(1);
    expect(worker.terminated).toBe(true);
    expect(painter.stats()).toMatchObject({ queued: 0, entries: 0, bytes: 0 });
    expect(painter.peek(cached, 160, 'light', 1)).toBeUndefined();
    await expect(painter.paint(cached, batchOf(cached), 160, 'light', { dpr: 1 })).rejects.toThrow(
      'disposed',
    );
  });

  it('starts no timer, interval, animation frame or idle callback', async () => {
    const counts = { timeout: 0, interval: 0, frame: 0, idle: 0 };
    const realTimeout = globalThis.setTimeout;
    vi.spyOn(globalThis, 'setTimeout').mockImplementation(((
      ...args: Parameters<typeof setTimeout>
    ) => {
      counts.timeout += 1;
      return realTimeout(...args);
    }) as typeof setTimeout);
    vi.spyOn(globalThis, 'setInterval').mockImplementation((() => {
      counts.interval += 1;
      return 0;
    }) as unknown as typeof setInterval);
    vi.stubGlobal('requestAnimationFrame', () => {
      counts.frame += 1;
      return 0;
    });
    vi.stubGlobal('requestIdleCallback', () => {
      counts.idle += 1;
      return 0;
    });
    try {
      const { painter } = setup();
      const pages = [pageOf(2), pageOf(0), pageOf(1)];
      await Promise.all(
        pages.map((page, i) =>
          painter.paint(page, batchOf(page), 160, 'light', { dpr: 2, priority: i }),
        ),
      );
      painter.invalidate((pages[0] as ThumbPage).id);
      await painter.paint(pages[0] as ThumbPage, batchOf(pages[0] as ThumbPage), 160, 'dark', {
        dpr: 2,
      });
      painter.setThemes(themes);
      await turns();
      expect(painter.stats().queued).toBe(0);
      expect(counts).toEqual({ timeout: 0, interval: 0, frame: 0, idle: 0 });
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

// Review of PR 100, finding 5: the lecture tiles showed a slide as blank paper.
describe('a page with a slide under its ink', () => {
  const rect = { x: 0, y: 0, w: 1000, h: 750 };

  /** A picture source that notes what it was asked for and what it handed out. */
  function slides(fail: Map<string, 'once' | 'permanent'> = new Map()) {
    const calls: { key: string; width: number }[] = [];
    const pictures: { key: string; closed: number; close(): void }[] = [];
    let running = 0;
    let peak = 0;
    const source: NonNullable<ThumbnailPainterOptions['pictures']> = async (key, width) => {
      calls.push({ key, width });
      running += 1;
      peak = Math.max(peak, running);
      try {
        await new Promise<void>((resolve) => setImmediate(resolve));
        const mode = fail.get(key);
        if (mode === 'once') {
          fail.delete(key);
          throw new Error('the core is busy');
        }
        if (mode === 'permanent') throw Object.assign(new Error('broken'), { permanent: true });
        const picture = {
          key,
          closed: 0,
          close() {
            this.closed += 1;
          },
        };
        pictures.push(picture);
        return picture as unknown as ImageBitmap;
      } finally {
        running -= 1;
      }
    };
    return {
      source,
      calls,
      pictures,
      peak: () => peak,
      open: () => pictures.filter((p) => p.closed === 0).length,
    };
  }

  const slidePage = (key: string, strokes = 0): ThumbPage => ({
    ...pageOf(strokes),
    background: { key, rect },
  });

  it('paints the slide under the ink, on light paper also in a dark theme', async () => {
    const s = slides();
    const { painter, worker } = setup({ pictures: s.source });
    const page = slidePage('deck#3', 2);
    const bitmap = (await painter.paint(page, batchOf(page), 160, 'dark', {
      dpr: 2,
    })) as unknown as FakeBitmap;
    // The picture as wide as the thumbnail shows the slide, sent with the job.
    expect(s.calls).toEqual([{ key: 'deck#3', width: 320 }]);
    expect(bitmap.job.picture).toBe(s.pictures[0]);
    expect(bitmap.strokes).toBe(2);
    // The page box says where the slide lies, and the renderer has a light theme for it.
    expect(worker.of('layout').at(-1)?.pages[0]?.backdrop).toEqual(rect);
    const theme = worker.of('theme').at(-1);
    expect(theme?.theme.tone).toBe('dark');
    expect(theme?.light.tone).toBe('light');
    // Given back once the page is painted.
    expect(s.pictures[0]?.closed).toBe(1);
  });

  it('sends the renderer a plain copy of where the slide lies', async () => {
    const s = slides();
    const { painter, worker } = setup({ pictures: s.source });
    // The Kurs screen's pages are reactive proxies: a worker cannot be sent one.
    const page: ThumbPage = {
      ...pageOf(0),
      background: { key: 'deck#1', rect: new Proxy({ ...rect }, {}) },
    };
    await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    const layout = worker.of('layout').at(-1);
    expect(() => structuredClone(layout)).not.toThrow();
    expect(layout?.pages[0]?.backdrop).toEqual(rect);
  });

  it('holds one picture at a time for a lecture of a hundred slides', async () => {
    const s = slides();
    const { painter } = setup({ pictures: s.source });
    const pages = Array.from({ length: 100 }, (_, i) => slidePage(`deck#${i + 1}`));
    let most = 0;
    const done = pages.map((page) =>
      painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 }).then((bitmap) => {
        most = Math.max(most, s.open());
        return bitmap;
      }),
    );
    await Promise.all(done);
    expect(s.calls).toHaveLength(100);
    expect(s.peak()).toBe(1);
    expect(most).toBeLessThanOrEqual(1);
    expect(s.open()).toBe(0);
    // The thumbnails themselves stay inside the cache's limits (64 bitmaps, 32 MiB).
    expect(painter.stats().entries).toBeLessThanOrEqual(64);
    expect(painter.stats().bytes).toBeLessThanOrEqual(32 * 1024 * 1024);
  });

  it('keeps a page with a slide apart from the same page without one', async () => {
    const s = slides();
    const { painter } = setup({ pictures: s.source });
    const plain = pageOf(0);
    const first = await painter.paint(plain, batchOf(plain), 160, 'light', { dpr: 1 });
    // An import put a slide under the page: the cached blank sheet is not its picture.
    const withSlide: ThumbPage = { ...plain, background: { key: 'deck#1', rect } };
    expect(painter.peek(withSlide, 160, 'light', 1)).toBeUndefined();
    const second = await painter.paint(withSlide, batchOf(withSlide), 160, 'light', { dpr: 1 });
    expect(second).not.toBe(first);
    expect((second as unknown as FakeBitmap).job.picture).toBeDefined();
    expect(painter.peek(withSlide, 160, 'light', 1)).toBe(second);
  });

  it('fails the paint when the picture fails for a passing reason, and asks again next time', async () => {
    const s = slides(new Map([['deck#1', 'once']]));
    const { painter, worker } = setup({ pictures: s.source });
    const page = slidePage('deck#1');
    await expect(painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 })).rejects.toThrow(
      'busy',
    );
    // Nothing was painted or cached: a blank sheet would have stayed for good.
    expect(worker.of('paint')).toHaveLength(0);
    expect(painter.peek(page, 160, 'light', 1)).toBeUndefined();
    const bitmap = await painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    expect((bitmap as unknown as FakeBitmap).job.picture).toBeDefined();
    expect(s.calls).toHaveLength(2);
  });

  it('paints light paper with the ink where the slide can never be drawn, and keeps that', async () => {
    const s = slides(new Map([['deck#1', 'permanent']]));
    const { painter, worker } = setup({ pictures: s.source });
    const page = slidePage('deck#1', 1);
    const bitmap = (await painter.paint(page, batchOf(page), 160, 'light', {
      dpr: 1,
    })) as unknown as FakeBitmap;
    expect(bitmap.job.picture).toBeUndefined();
    expect(bitmap.strokes).toBe(1);
    expect(worker.of('layout').at(-1)?.pages[0]?.backdrop).toEqual(rect);
    expect(painter.peek(page, 160, 'light', 1)).toBe(bitmap);
    expect(s.calls).toHaveLength(1);
  });

  it('asks for no picture when the page has none or the painter has no source', async () => {
    const s = slides();
    const withSource = setup({ pictures: s.source });
    const plain = pageOf(0);
    await withSource.painter.paint(plain, batchOf(plain), 160, 'light', { dpr: 1 });
    expect(s.calls).toHaveLength(0);
    const without = setup();
    const page = slidePage('deck#1');
    const bitmap = await without.painter.paint(page, batchOf(page), 160, 'light', { dpr: 1 });
    expect((bitmap as unknown as FakeBitmap).job.picture).toBeUndefined();
  });
});
