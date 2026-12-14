// The bench page of the thumbnail painter, driven by packages/ink/bench/thumbs.spec.ts. Like the
// Kurs screen it mounts no engine: one painter and a page of synthetic handwriting.
//
// `?strokes=N` sets the number of strokes (default 400). `?engine=1` also mounts an InkEngine
// with the same page, the reference for the pixel comparison. `?renderer=main` takes
// OffscreenCanvas away before anything starts, as on a WebView without it: the painter (and the
// engine) paint on the main thread. `?worker=broken` gives the painter a worker that answers
// every job with `failed`, as a worker that has no 2D context does.

import {
  IdGenerator,
  decodeInkBatch,
  encodeInkBatch,
  type InkRecord,
  type Paper,
} from '@paigares/api';
import { encodeSyntheticStroke } from '@paigares/api/mock';
import { InkEngine } from '../../engine';
import { themeOf } from '../../render/theme';
import { A4_HEIGHT } from '../../units';
import { wasmBytes } from '../../wasm/bytes';
import { InkCore } from '../../wasm/core';
import { bucketOf } from '../cache';
import { createThumbnailPainter } from '../painter';
import { allStrokesOf } from '../prepare';
import type { PaperTone, ThumbnailPainter, ThumbnailPainterOptions, ThumbPage } from '../types';

/** What the comparison of a thumbnail with the engine's rendering of the same page found. */
export interface Comparison {
  /** Size of the thumbnail and of the engine's picture in device px. */
  width: number;
  height: number;
  referenceWidth: number;
  referenceHeight: number;
  /** Pixels where any channel differs at all, and by more than `tolerance`. */
  differing: number;
  beyond: number;
  /** The largest difference of one channel, 0 to 255. */
  maxDifference: number;
  /** Pixels of the thumbnail that differ from the same paper without ink: the ink is there. */
  ink: number;
  /** Pixels of the empty paper that are not the paper colour: the pattern is there. */
  pattern: number;
}

export interface ThumbBench {
  painter: ThumbnailPainter;
  page: ThumbPage;
  batch: Uint8Array;
  /** Paints the page with the painter and with the engine and compares the pixels. */
  compare(o: {
    css: number;
    dpr: number;
    tone: PaperTone;
    paper: Paper;
    tolerance: number;
  }): Promise<Comparison>;
  /** Paints the page `runs` times without the cache; ms per paint, the first one apart. */
  time(runs: number, css: number, dpr: number): Promise<{ first: number; runs: number[] }>;
  /** The painter's main-thread work per page (decoding the batch, the stroke boxes) in ms. */
  prepare(runs: number): Promise<number[]>;
  /** A painter with a cache of two bitmaps and three pages: which bitmaps are closed after. */
  evict(): Promise<{ closed: boolean[]; sameAgain: boolean; entries: number; bytes: number }>;
}

declare global {
  interface Window {
    thumbBench?: ThumbBench;
    thumbBenchError?: string;
    __wakeups: { timeout: number; interval: number; frame: number; idle: number };
  }
}

const themes = { light: themeOf('light'), dark: themeOf('dark') };

/** A small seeded generator (mulberry32), so every run paints the same page. */
function seeded(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * A page of synthetic handwriting: `n` letter-sized strokes in rows over the whole A4 page, in
 * all tools and inks, with highlighter bands, moved strokes and style overrides in between.
 * Generated, never anyone's writing.
 */
function handwriting(n: number, seed: number): InkRecord[] {
  const rand = seeded(seed);
  const ids = new IdGenerator();
  const records: InkRecord[] = [];
  const perRow = 40;
  const rows = Math.max(1, Math.ceil(n / perRow));
  const rowStep = Math.min(26, (A4_HEIGHT - 130) / rows);
  const t0 = 1_765_000_000_000;
  for (let i = 0; i < n; i++) {
    const row = Math.floor(i / perRow);
    const col = i % perRow;
    const y0 = 70 + row * rowStep + rand() * 3;
    if (i % 53 === 7) {
      // A highlighter band over a few words of this row.
      const x0 = 60 + rand() * 500;
      records.push({
        id: ids.next(),
        stroke: encodeSyntheticStroke({
          tool: 'highlighter',
          colour: 16 + Math.floor(rand() * 5),
          width: 1200,
          t0: t0 + i * 400,
          dur: 600,
          points: Array.from(
            { length: 14 },
            (_, k) => [x0 + k * 16, y0 + 2 * Math.sin(k)] as const,
          ),
        }),
      });
      continue;
    }
    const x0 = 60 + col * 22 + rand() * 4;
    const count = 16 + Math.floor(rand() * 25);
    const w = 10 + rand() * 8;
    const h = 5 + rand() * 7;
    const phase = rand() * Math.PI * 2;
    const turns = 3 + rand() * 4;
    const points = Array.from({ length: count }, (_, k) => {
      const t = k / (count - 1);
      return [
        x0 + t * w + 2 * Math.sin(phase + t * 9),
        y0 + h * Math.sin(phase + t * turns),
      ] as const;
    });
    const pick = rand();
    const record: InkRecord = {
      id: ids.next(),
      stroke: encodeSyntheticStroke({
        tool: pick < 0.7 ? 'fountain' : pick < 0.88 ? 'ballpoint' : 'pencil',
        colour: rand() < 0.7 ? 0 : Math.floor(rand() * 8),
        width: 120 + Math.floor(rand() * 160),
        t0: t0 + i * 400,
        dur: 300,
        points,
      }),
    };
    // What a lasso leaves behind: moved and scaled strokes, other colours, another width.
    if (i % 37 === 5) record.xf = [1.4, 0, 0, 1.4, -0.4 * x0 + 6, -0.4 * y0 - 4];
    if (i % 41 === 9) record.style = { colour: { code: 2 } };
    if (i % 97 === 11) {
      record.style = { colour: { code: 255, r: 180, g: 40, b: 120, tone: 0 }, width: 320 };
    }
    records.push(record);
  }
  return records;
}

function pixels(image: ImageBitmap | HTMLCanvasElement): ImageData {
  const canvas = document.createElement('canvas');
  canvas.width = image.width;
  canvas.height = image.height;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) throw new Error('no 2d context');
  ctx.drawImage(image, 0, 0);
  return ctx.getImageData(0, 0, canvas.width, canvas.height);
}

/** Pixels of `a` that differ from `b` in any channel by more than `tolerance`, and the largest gap. */
function difference(
  a: Uint8ClampedArray,
  b: Uint8ClampedArray,
  tolerance: number,
): { count: number; max: number } {
  let count = 0;
  let max = 0;
  for (let i = 0; i < a.length; i += 4) {
    let gap = 0;
    for (let c = 0; c < 4; c++) {
      gap = Math.max(gap, Math.abs((a[i + c] as number) - (b[i + c] as number)));
    }
    if (gap > tolerance) count += 1;
    if (gap > max) max = gap;
  }
  return { count, max };
}

async function start(): Promise<void> {
  const params = new URLSearchParams(location.search);
  if (params.get('renderer') === 'main') Reflect.deleteProperty(window, 'OffscreenCanvas');
  const host = document.getElementById('host');
  if (!host) throw new Error('no host element');

  const wasm = await wasmBytes();
  const options: ThumbnailPainterOptions = { themes, wasm };
  if (params.get('worker') === 'broken') {
    const source =
      "onmessage = (e) => { if (e.data.type === 'paint') postMessage({ type: 'failed', " +
      "message: 'no 2d context on OffscreenCanvas' }); };";
    const url = URL.createObjectURL(new Blob([source], { type: 'text/javascript' }));
    options.renderer = () => new Worker(url);
  }
  const painter = createThumbnailPainter(options);

  const ids = new IdGenerator();
  const strokes = Number(params.get('strokes') ?? 400);
  const records = handwriting(strokes, 20261213);
  const page: ThumbPage = {
    id: ids.next(),
    rev: 1,
    strokes: records.length,
    paper: { pattern: 'grid', format: 'a4' },
  };
  const batch = encodeInkBatch({ page: page.id, rev: page.rev, records });

  let engine: InkEngine | undefined;
  if (params.get('engine') === '1') {
    engine = await InkEngine.mount(host, { theme: themes.light, ids, paper: page.paper });
    engine.setLayout([{ id: page.id, top: 0, height: A4_HEIGHT }]);
    engine.setPageInk(page.id, decodeInkBatch(batch).records);
  }

  const bench: ThumbBench = {
    painter,
    page,
    batch,
    async compare({ css, dpr, tone, paper, tolerance }) {
      if (!engine) throw new Error('open the page with ?engine=1');
      engine.setTheme(themes[tone]);
      engine.setPaper(paper);
      const reference = pixels(await engine.thumbnail(page.id, bucketOf(css * dpr)));
      const same = { ...page, paper };
      const thumb = pixels(await painter.paint(same, batch, css, tone, { dpr }));
      const empty = pixels(
        await painter.paint({ ...same, id: ids.next(), strokes: 0 }, batch, css, tone, { dpr }),
      );
      // The paper colour alone: the first pixels are the page's edge, so take one inside it.
      const flat = new Uint8ClampedArray(empty.data.length);
      const inside = (Math.floor(empty.height / 2) * empty.width + 3) * 4;
      for (let i = 0; i < flat.length; i += 4) flat.set(empty.data.subarray(inside, inside + 4), i);
      const sized = reference.width === thumb.width && reference.height === thumb.height;
      const gap = sized
        ? difference(thumb.data, reference.data, tolerance)
        : { count: thumb.width * thumb.height, max: 255 };
      return {
        width: thumb.width,
        height: thumb.height,
        referenceWidth: reference.width,
        referenceHeight: reference.height,
        differing: sized ? difference(thumb.data, reference.data, 0).count : gap.count,
        beyond: gap.count,
        maxDifference: gap.max,
        ink: difference(thumb.data, empty.data, 0).count,
        pattern: difference(empty.data, flat, 0).count,
      };
    },
    async time(runs, css, dpr) {
      const once = async () => {
        painter.invalidate(page.id);
        const t0 = performance.now();
        await painter.paint(page, batch, css, 'light', { dpr });
        return performance.now() - t0;
      };
      const first = await once();
      const times: number[] = [];
      for (let i = 0; i < runs; i++) times.push(await once());
      return { first, runs: times };
    },
    async prepare(runs) {
      const core = await InkCore.load(wasm);
      const times: number[] = [];
      for (let i = 0; i < runs; i++) {
        const t0 = performance.now();
        allStrokesOf(core, decodeInkBatch(batch).records);
        times.push(performance.now() - t0);
      }
      return times;
    },
    async evict() {
      const small = createThumbnailPainter({ ...options, cache: { entries: 2 } });
      const pages = [0, 1, 2].map(() => ({ ...page, id: ids.next(), strokes: 0 }));
      const bitmaps: ImageBitmap[] = [];
      for (const p of pages) bitmaps.push(await small.paint(p, batch, 160, 'light', { dpr: 1 }));
      const last = pages[2] as ThumbPage;
      const again = await small.paint(last, batch, 160, 'light', { dpr: 1 });
      const stats = small.stats();
      // A closed ImageBitmap has no size.
      const closed = bitmaps.map((b) => b.width === 0);
      small.dispose();
      return {
        closed,
        sameAgain: again === bitmaps[2],
        entries: stats.entries,
        bytes: stats.bytes,
      };
    },
  };
  window.thumbBench = bench;
}

start().catch((error: unknown) => {
  window.thumbBenchError = String(error);
});
