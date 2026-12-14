// The thumbnail painter of the Kurs screen (src/thumbs) in Chromium: its pixels against the
// engine's rendering of the same page, the paint time of a full A4 page, the cache with real
// bitmaps, and the idle rule. The numbers are printed and attached as `thumbs.json`.
//
// | Measure | Target | From |
// | --- | --- | --- |
// | A thumbnail against the engine's page at the same scale | at most 0.1 % of the pixels differ by more than 8 of 255 | docs/screens/course.md, `thumb.ready` |
// | A thumbnail not cached: A4, 2,000 strokes, 160 CSS px at DPR 2 | p95 ≤ 300 ms from the worker | docs/screens/course.md, "Performance" |
// | Wake-ups over 3 s after the last paint | 0 | budget row 12 |
//
// The bench page lives next to the painter (src/thumbs/bench) and is built and served by this
// file, apart from the engine's bench page that the Playwright config serves.

import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test, type Page } from '@playwright/test';
import { build, preview, type PreviewServer } from 'vite';
import type { Comparison, ThumbBench } from '../src/thumbs/bench/main';

declare global {
  interface Window {
    thumbBench?: ThumbBench;
    thumbBenchError?: string;
    __wakeups: { timeout: number; interval: number; frame: number; idle: number };
  }
}

/** Pixels may differ by this much of 255 in a channel before they count. */
const TOLERANCE = 8;
/** The share of pixels that may differ by more. */
const MAX_SHARE = 0.001;

let server: PreviewServer | undefined;
let outDir: string | undefined;
let origin = '';

test.beforeAll(async () => {
  const root = fileURLToPath(new URL('../src/thumbs/bench/', import.meta.url));
  // A directory and a port of this run alone, so two runs at once (two agents, or CI next to a
  // local run) do not take each other's build or server away.
  outDir = await mkdtemp(join(tmpdir(), 'paigares-thumbs-bench-'));
  // Built like the app and like the engine's bench: minified, the worker as a module.
  const shared = { configFile: false as const, root, base: './', logLevel: 'error' as const };
  await build({
    ...shared,
    build: {
      outDir,
      emptyOutDir: true,
      target: ['es2022', 'chrome111', 'safari16'],
      modulePreload: { polyfill: false },
    },
    worker: { format: 'es' },
  });
  server = await preview({
    ...shared,
    build: { outDir },
    preview: { port: 0, host: '127.0.0.1' },
  });
  const address = server.httpServer.address();
  if (address === null || typeof address === 'string') throw new Error('no port for the bench');
  origin = `http://127.0.0.1:${address.port}`;
});

test.afterAll(async () => {
  await server?.close();
  if (outDir) await rm(outDir, { recursive: true, force: true });
});

async function open(page: Page, query = ''): Promise<string[]> {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await page.goto(`${origin}/${query}`);
  await page.waitForFunction(
    () => window.thumbBench !== undefined || window.thumbBenchError !== undefined,
  );
  expect(await page.evaluate(() => window.thumbBenchError)).toBeUndefined();
  return errors;
}

function quantile(sorted: number[], q: number): number {
  const at = Math.min(sorted.length - 1, Math.ceil(q * sorted.length) - 1);
  return sorted[Math.max(0, at)] ?? 0;
}

function summary(times: number[]): { p50: number; p95: number; max: number; n: number } {
  const sorted = [...times].sort((a, b) => a - b);
  const round = (v: number) => Math.round(v * 10) / 10;
  return {
    p50: round(quantile(sorted, 0.5)),
    p95: round(quantile(sorted, 0.95)),
    max: round(sorted[sorted.length - 1] ?? 0),
    n: sorted.length,
  };
}

const CASES = [
  { name: 'grid, light', tone: 'light', paper: { pattern: 'grid', format: 'a4' } },
  { name: 'grid, dark', tone: 'dark', paper: { pattern: 'grid', format: 'a4' } },
  { name: 'lined, light', tone: 'light', paper: { pattern: 'lined', format: 'a4' } },
  { name: 'dotted, dark', tone: 'dark', paper: { pattern: 'dotted', format: 'a4' } },
  { name: 'blank, light', tone: 'light', paper: { pattern: 'blank', format: 'a4' } },
  { name: 'lined, endless, light', tone: 'light', paper: { pattern: 'lined', format: 'endless' } },
] as const;

/**
 * Which renderer paints: the worker, the main thread from the start, or the main thread after
 * the worker failed. `p95` is the ceiling for an uncached thumbnail of a full page in ms.
 *
 * The worker's ceiling is the target of docs/screens/course.md (300 ms on a desktop). The
 * main-thread renderer paints at most 8 ms per idle period (render/renderer.ts), and Chromium
 * hands out one idle period per 50 ms on a still page, so the same page takes seven to ten
 * periods there: 250 to 460 ms were measured. Chromium always has OffscreenCanvas; this mode
 * stands in for a WebView without it, and its ceiling of one second only guards against
 * regressions until R1 is measured.
 */
const MODES = [
  { name: 'worker', query: '', p95: 300 },
  { name: 'main thread (no OffscreenCanvas)', query: '&renderer=main', p95: 1000 },
  { name: 'main thread after the worker failed', query: '&worker=broken', p95: 1000 },
] as const;

for (const mode of MODES) {
  test(`a thumbnail shows the page as the engine paints it: ${mode.name}`, async ({
    page,
  }, testInfo) => {
    const errors = await open(page, `?engine=1&strokes=600${mode.query}`);
    const results: Record<string, Comparison> = {};
    for (const c of CASES) {
      // 160 CSS px at DPR 2 (the 320 bucket) and at DPR 1.
      for (const dpr of [2, 1]) {
        const result = await page.evaluate(
          ({ tone, paper, dpr, tolerance }) => {
            const bench = window.thumbBench;
            if (!bench) throw new Error('no bench');
            return bench.compare({ css: 160, dpr, tone, paper, tolerance });
          },
          { tone: c.tone, paper: c.paper, dpr, tolerance: TOLERANCE },
        );
        results[`${c.name}, DPR ${dpr}`] = result;
        const size = dpr === 2 ? { width: 320, height: 453 } : { width: 160, height: 226 };
        expect(result, c.name).toMatchObject({
          ...size,
          referenceWidth: size.width,
          referenceHeight: size.height,
        });
        const total = result.width * result.height;
        expect(result.beyond, `${c.name}: pixels beyond the tolerance`).toBeLessThanOrEqual(
          total * MAX_SHARE,
        );
        // The comparison is not between two empty sheets: there is ink, and a pattern where
        // the paper has one.
        expect(result.ink, `${c.name}: ink pixels`).toBeGreaterThan(total * 0.02);
        if (c.paper.pattern === 'blank') {
          // Only the page's edge.
          expect(result.pattern).toBeLessThan(2 * (result.width + result.height));
        } else {
          expect(result.pattern, `${c.name}: pattern pixels`).toBeGreaterThan(result.height);
        }
      }
    }
    const wakeups = await page.evaluate(() => window.__wakeups);
    // The main-thread renderer paints in idle slices; the worker needs none.
    if (mode.name === 'worker') expect(wakeups.idle).toBe(0);
    else expect(wakeups.idle).toBeGreaterThan(0);
    const worst = Object.values(results).reduce(
      (w, r) => ({
        differing: Math.max(w.differing, r.differing),
        beyond: Math.max(w.beyond, r.beyond),
        maxDifference: Math.max(w.maxDifference, r.maxDifference),
      }),
      { differing: 0, beyond: 0, maxDifference: 0 },
    );
    console.log(`thumbnail against engine, ${mode.name}: worst case ${JSON.stringify(worst)}`);
    await testInfo.attach('thumbs.json', {
      body: JSON.stringify({ mode: mode.name, worst, results }, null, 2),
      contentType: 'application/json',
    });
    expect(errors).toEqual([]);
  });
}

for (const mode of MODES.slice(0, 2)) {
  test(`paint time of an A4 page with 2,000 strokes at 160 CSS px and DPR 2: ${mode.name}`, async ({
    page,
  }, testInfo) => {
    const errors = await open(page, `?strokes=2000${mode.query}`);
    const measured = await page.evaluate(async () => {
      const bench = window.thumbBench;
      if (!bench) throw new Error('no bench');
      const paint = await bench.time(40, 160, 2);
      const prepare = await bench.prepare(40);
      return {
        strokes: bench.page.strokes,
        batchBytes: bench.batch.length,
        paint,
        prepare,
        stats: bench.painter.stats(),
      };
    });
    expect(measured.strokes).toBe(2000);
    const paint = summary(measured.paint.runs);
    const prepare = summary(measured.prepare);
    const report = {
      mode: mode.name,
      strokes: measured.strokes,
      batchBytes: measured.batchBytes,
      bitmap: '320 × 453 device px',
      firstPaintMs: Math.round(measured.paint.first * 10) / 10,
      paintMs: paint,
      mainThreadPrepareMs: prepare,
    };
    console.log(`thumbnail paint time: ${JSON.stringify(report)}`);
    await testInfo.attach('thumbs.json', {
      body: JSON.stringify(report, null, 2),
      contentType: 'application/json',
    });
    // Every run missed the cache and painted; the cache holds the one page.
    expect(measured.stats.painted).toBe(41);
    expect(measured.stats).toMatchObject({ hits: 0, queued: 0, entries: 1, bytes: 320 * 453 * 4 });
    expect(paint.p95).toBeLessThanOrEqual(mode.p95);
    expect(errors).toEqual([]);
  });

  test(`no timer, animation frame or idle callback after the last paint: ${mode.name}`, async ({
    page,
  }) => {
    const errors = await open(page, `?strokes=400${mode.query}`);
    const during = await page.evaluate(async () => {
      const bench = window.thumbBench;
      if (!bench) throw new Error('no bench');
      const zero = () => {
        window.__wakeups.timeout = 0;
        window.__wakeups.interval = 0;
        window.__wakeups.frame = 0;
        window.__wakeups.idle = 0;
      };
      // Whatever fired while the page loaded is not the painter's (the test's own wait for
      // the page polls with animation frames).
      zero();
      // A screen of thumbnails: six empty sheets asked for at once, then the written page
      // twelve times in both tones without the cache, then once more from the cache.
      await Promise.all(
        Array.from({ length: 6 }, (_, i) =>
          bench.painter.paint(
            { ...bench.page, id: crypto.randomUUID(), strokes: 0 },
            bench.batch,
            160,
            'light',
            { dpr: 2, priority: i },
          ),
        ),
      );
      for (let i = 0; i < 12; i++) {
        bench.painter.invalidate(bench.page.id);
        await bench.painter.paint(bench.page, bench.batch, 160, i % 2 ? 'dark' : 'light', {
          dpr: 2,
        });
      }
      await bench.painter.paint(bench.page, bench.batch, 160, 'dark', { dpr: 2 });
      const w = { ...window.__wakeups };
      // From here on, nothing may fire.
      zero();
      return { wakeups: w, stats: bench.painter.stats() };
    });
    expect(during.stats).toMatchObject({ painted: 18, hits: 1, queued: 0, entries: 7 });
    // The painter itself never asks for a timer or a frame, also while it paints.
    expect(during.wakeups).toMatchObject({ timeout: 0, interval: 0, frame: 0 });
    await page.waitForTimeout(3000);
    const after = await page.evaluate(() => ({
      wakeups: window.__wakeups,
      stats: window.thumbBench?.painter.stats(),
    }));
    console.log(`thumbnail idle, ${mode.name}: ${JSON.stringify(after.wakeups)} over 3 s`);
    expect(after.wakeups).toEqual({ timeout: 0, interval: 0, frame: 0, idle: 0 });
    expect(after.stats?.queued).toBe(0);
    expect(errors).toEqual([]);
  });
}

test('the cache hands out the same bitmap again and closes what it evicts', async ({ page }) => {
  const errors = await open(page, '?strokes=50');
  const result = await page.evaluate(() => window.thumbBench?.evict());
  // Three pages into a cache of two: the first bitmap is closed, the others live.
  expect(result).toEqual({
    closed: [true, false, false],
    sameAgain: true,
    entries: 2,
    bytes: 2 * 160 * 226 * 4,
  });
  expect(errors).toEqual([]);
});
