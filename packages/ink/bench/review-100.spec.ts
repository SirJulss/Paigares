// Regression tests of the engine in a real browser for the review of PR 100 (23 December
// 2026): the page under the pen (finding 3), ink on a slide in a dark theme (4), slides in
// thumbnails (5), a picture that started before the pen came down (8), a slide that failed
// once (10) and the memory of the slides (13). Each test failed before its fix.

import { expect, test, type Page } from '@playwright/test';
import type { Bench } from './main';

declare global {
  interface Window {
    bench?: Bench;
    benchError?: string;
  }
}

const A4 = 1414.29;
const GAP = 24;
const MIB = 1024 * 1024;
const SLIDE = [48, 96, 192];

async function open(page: Page, query = ''): Promise<void> {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  await page.goto(`/${query}`);
  await page.waitForFunction(() => window.bench !== undefined || window.benchError !== undefined);
  expect(await page.evaluate(() => window.benchError)).toBeUndefined();
  await page.waitForFunction(() => (window.bench?.engine.info().tiles ?? 0) > 0);
  expect(errors).toEqual([]);
}

/** The tiles show everything, and nothing waits on the live layer. */
async function settle(page: Page): Promise<void> {
  await page.waitForFunction(
    () =>
      window.bench?.engine.info().parked === 0 &&
      document.querySelector('[data-tiles]')?.getAttribute('data-tiles') === 'ready',
  );
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
}

type Point = [number, number];

function line(x0: number, y0: number, x1: number, y1: number, n = 12): Point[] {
  return Array.from({ length: n + 1 }, (_, i) => [
    x0 + ((x1 - x0) * i) / n,
    y0 + ((y1 - y0) * i) / n,
  ]);
}

/** Pen events on the host: `down`, then `moves`, then with `up` the lift. */
async function pen(
  page: Page,
  id: number,
  part: { down?: Point; moves?: Point[]; up?: Point },
): Promise<void> {
  await page.evaluate(
    async ([pointerId, p]) => {
      const host = document.getElementById('host') as HTMLElement;
      const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
      const event = (name: string, [x, y]: [number, number], buttons: number) =>
        new PointerEvent(name, {
          pointerId,
          pointerType: 'pen',
          clientX: x,
          clientY: y,
          pressure: buttons ? 0.5 : 0,
          buttons,
          button: name === 'pointermove' ? -1 : 0,
          bubbles: true,
          cancelable: true,
        });
      if (p.down) host.dispatchEvent(event('pointerdown', p.down, 1));
      for (const at of p.moves ?? []) {
        await frame();
        host.dispatchEvent(event('pointermove', at, 1));
      }
      if (p.up) {
        host.dispatchEvent(event('pointerup', p.up, 0));
        await frame();
      }
    },
    [id, part] as const,
  );
}

let nextPointer = 7000;

/** One whole pen contact along `points` (client px). */
async function stroke(page: Page, points: Point[]): Promise<void> {
  const first = points[0] as Point;
  const last = points[points.length - 1] as Point;
  await pen(page, nextPointer++, { down: first, moves: points.slice(1), up: last });
}

const counts = (page: Page) =>
  page.evaluate(() => {
    const bench = window.bench;
    return bench ? bench.pages.map((id) => bench.engine.strokeCount(id)) : [];
  });

/** Where the ink of a page is on screen, in CSS px of the host. */
const inkOnScreen = (page: Page, index: number) =>
  page.evaluate((i) => {
    const bench = window.bench;
    const id = bench?.pages[i];
    const bounds = id ? bench.engine.inkBounds(id) : undefined;
    return id && bounds ? bench.engine.screenRect(id, bounds) : undefined;
  }, index);

/**
 * Lays the bench's pages out again: `extraAbove` new pages before page `before`, and the
 * heights given by index. Answers nothing; the bench's `pages` stay the pages of the test.
 */
async function relayout(
  page: Page,
  change: { extraAbove?: number; before?: number; heights?: Record<number, number>; drop?: number },
): Promise<void> {
  await page.evaluate(
    ([c, a4, gap]) => {
      const bench = window.bench;
      if (!bench) return;
      const ids = bench.pages.filter((_, i) => i !== c.drop);
      const list: { id: string; height: number }[] = [];
      bench.pages.forEach((id, i) => {
        if (i === (c.before ?? 0)) {
          for (let k = 0; k < (c.extraAbove ?? 0); k++) {
            list.push({ id: `0190aaaa-0000-7000-8000-${String(k).padStart(12, '0')}`, height: a4 });
          }
        }
        if (ids.includes(id)) list.push({ id, height: c.heights?.[i] ?? a4 });
      });
      let top = 0;
      bench.engine.setLayout(
        list.map((p) => {
          const at = { id: p.id, top, height: p.height };
          top += p.height + gap;
          return at;
        }),
      );
    },
    [change, A4, GAP] as const,
  );
}

const scrollTo = (page: Page, index: number, y = 0) =>
  page.evaluate(
    ([i, offset]) => {
      const bench = window.bench;
      const id = bench?.pages[i];
      if (id) bench.engine.scrollTo(id, offset);
    },
    [index, y] as const,
  );

// ----- finding 3: the page under the pen never moves by itself -----

test('pages that come in above the page written on leave it where it is on the screen', async ({
  page,
}) => {
  await open(page);
  await scrollTo(page, 2, 100);
  await stroke(page, line(300, 300, 500, 300));
  await settle(page);
  expect(await counts(page)).toEqual([0, 0, 1]);
  const before = await inkOnScreen(page, 2);
  expect(before?.y).toBeGreaterThan(250);

  // An import ends: twelve slides go in before the page the person writes on.
  await relayout(page, { extraAbove: 12, before: 2 });
  await settle(page);
  const after = await inkOnScreen(page, 2);
  expect(after?.x).toBeCloseTo(before?.x ?? NaN, 3);
  expect(after?.y).toBeCloseTo(before?.y ?? NaN, 3);
  // The page shown is still that page, and the next stroke lands on it, under the first.
  const view = await page.evaluate(() => window.bench?.engine.viewport());
  expect(view?.page).toBe(await page.evaluate(() => window.bench?.pages[2]));
  await stroke(page, line(300, 340, 500, 340));
  await settle(page);
  expect(await counts(page)).toEqual([0, 0, 2]);
  const both = await inkOnScreen(page, 2);
  expect(both?.height).toBeGreaterThan(30);
  expect(both?.height).toBeLessThan(60);
});

test('a layout that changes during a stroke leaves the stroke on its page and under the pen', async ({
  page,
}) => {
  await open(page);
  await scrollTo(page, 1, 200);
  const id = nextPointer++;
  await pen(page, id, { down: [300, 400], moves: line(300, 400, 400, 400, 6) });
  // Another window adds five pages above while the pen is down: nothing moves under it.
  await relayout(page, { extraAbove: 5, before: 1 });
  expect(await page.evaluate(() => window.bench?.engine.viewport().page)).toBe(
    await page.evaluate(() => window.bench?.pages[1]),
  );
  await pen(page, id, { moves: line(400, 400, 500, 400, 6), up: [500, 400] });
  await settle(page);
  // One stroke, on the page it began on, and where the pen drew it.
  expect(await counts(page)).toEqual([0, 1, 0]);
  const ops = await page.evaluate(() => window.bench?.ops ?? []);
  expect(ops.map((o) => (o.type === 'add' ? o.page : o.type))).toEqual([
    await page.evaluate(() => window.bench?.pages[1]),
  ]);
  const host = await page.locator('#host').boundingBox();
  const ink = await inkOnScreen(page, 1);
  expect((ink?.x ?? 0) + (host?.x ?? 0)).toBeGreaterThan(290);
  expect((ink?.x ?? 0) + (host?.x ?? 0)).toBeLessThan(302);
  expect((ink?.y ?? 0) + (ink?.height ?? 0) / 2 + (host?.y ?? 0)).toBeCloseTo(400, 0);
  // And the next stroke lands on the same page.
  await stroke(page, line(300, 440, 500, 440));
  await settle(page);
  expect(await counts(page)).toEqual([0, 2, 0]);
});

test('a page above that grows leaves the page in view where it is', async ({ page }) => {
  await open(page);
  await scrollTo(page, 1, 100);
  await stroke(page, line(300, 300, 500, 300));
  await settle(page);
  const before = await inkOnScreen(page, 1);
  // Endless paper: ink from another device makes the page above 600 units taller.
  await relayout(page, { heights: { 0: A4 + 600 } });
  await settle(page);
  const after = await inkOnScreen(page, 1);
  expect(after?.y).toBeCloseTo(before?.y ?? NaN, 3);
});

test('when the page written on goes, the other page on screen keeps its place', async ({
  page,
}) => {
  await open(page);
  // The end of page 1 and the start of page 2 are on screen; the person wrote on page 1.
  await scrollTo(page, 0, A4 - 300);
  await stroke(page, line(300, 100, 500, 100));
  await stroke(page, line(300, 500, 500, 500));
  await settle(page);
  expect(await counts(page)).toEqual([1, 1, 0]);
  const before = await inkOnScreen(page, 1);
  // Page 1 goes to the trash in another window, and two pages come in above.
  await relayout(page, { drop: 0, extraAbove: 2, before: 1 });
  await settle(page);
  const after = await inkOnScreen(page, 1);
  expect(after?.y).toBeCloseTo(before?.y ?? NaN, 3);
});

// ----- finding 4: ink on a slide in a dark theme -----

/** The colour of the overlay canvas at a client point. */
const overlayAt = (page: Page, x: number, y: number) =>
  page.evaluate(
    ([cx, cy]) => {
      const host = document.getElementById('host') as HTMLElement;
      const canvases = [...host.children].filter((c) => c instanceof HTMLCanvasElement);
      const overlay = canvases[canvases.length - 1] as HTMLCanvasElement;
      const box = overlay.getBoundingClientRect();
      const k = overlay.width / box.width;
      const data = overlay
        .getContext('2d')
        ?.getImageData(Math.round((cx - box.left) * k), Math.round((cy - box.top) * k), 1, 1).data;
      return data ? [...data] : [];
    },
    [x, y] as const,
  );

test('selected ink on a slide keeps the light ink in a dark theme, and its frame the light accent', async ({
  page,
}) => {
  await open(page, '?slides=3&theme=dark');
  await page.waitForFunction(() => (window.bench?.engine.info().backdrops ?? 0) > 0);
  // A thick horizontal stroke on the slide, then it is selected.
  await page.evaluate(() =>
    window.bench?.engine.setTool({
      kind: 'pen',
      pen: { tool: 'ballpoint', colour: { ink: 'ink' }, width: 1200 },
    }),
  );
  await stroke(page, line(300, 300, 500, 300));
  await settle(page);
  await page.evaluate(() => {
    const bench = window.bench;
    const op = bench?.ops.find((o) => o.type === 'add');
    if (!bench || op?.type !== 'add') return;
    bench.engine.setTool({ kind: 'lasso' });
    bench.engine.select(
      op.page,
      op.records.map((r) => r.id),
    );
  });
  // In the middle of the stroke the overlay shows the stroke itself: the light theme's ink
  // (#1b1f2a), not the dark theme's (#ecebe7), which is all but white on the white slide.
  const [r, g, b, a] = await overlayAt(page, 400, 300);
  expect(a).toBe(255);
  expect([r, g, b]).toEqual([0x1b, 0x1f, 0x2a]);
});

// ----- finding 5: slides in thumbnails -----

/** Paints the thumbnail of a page and reads the colours at points given as shares of its size. */
const thumbAt = (page: Page, index: number, points: Point[]) =>
  page.evaluate(
    async ([i, list]) => {
      const bench = window.bench;
      const id = bench?.pages[i];
      if (!bench || !id) return [];
      const image = await bench.engine.thumbnail(id, 240);
      const canvas = document.createElement('canvas');
      canvas.width = image.width;
      canvas.height = image.height;
      const ctx = canvas.getContext('2d');
      ctx?.drawImage(image, 0, 0);
      if ('close' in image) image.close();
      return list.map(([x, y]) => {
        const data = ctx?.getImageData(
          Math.round(x * canvas.width),
          Math.round(y * canvas.height),
          1,
          1,
        ).data;
        return data ? [data[0], data[1], data[2]] : [];
      });
    },
    [index, points] as const,
  );

test('the thumbnail of a slide far from the view shows the slide with the ink on it', async ({
  page,
}) => {
  await open(page, '?slides=100');
  await page.waitForFunction(() => (window.bench?.engine.info().backdrops ?? 0) > 0);
  // Ink on slide 80, then back to the top: the renderer has no picture of slide 80 then.
  await scrollTo(page, 79, 0);
  await page.evaluate(() =>
    window.bench?.engine.setTool({
      kind: 'pen',
      pen: { tool: 'ballpoint', colour: { ink: 'red' }, width: 2400 },
    }),
  );
  const host = await page.locator('#host').boundingBox();
  const y = (host?.y ?? 0) + 200;
  await stroke(page, line(300, y, 900, y));
  await settle(page);
  const ink = await inkOnScreen(page, 79);
  const sheet = await page.evaluate(() => {
    const bench = window.bench;
    const id = bench?.pages[79];
    return id ? bench.engine.screenRect(id, { x: 0, y: 0, w: 1000, h: 1414.29 }) : undefined;
  });
  if (!ink || !sheet) throw new Error('no ink on slide 80');
  await scrollTo(page, 0, 0);
  await page.waitForFunction(() => {
    const bench = window.bench;
    return bench?.engine.viewport().page === bench?.pages[0] && bench?.slides?.running === 0;
  });
  // On the slide beside the ink: the slide's colour. On the ink: red. Below the slide: paper.
  const onInk: Point = [
    (ink.x + ink.width / 2 - sheet.x) / sheet.width,
    (ink.y + ink.height / 2 - sheet.y) / sheet.height,
  ];
  const [slide, red, paper] = await thumbAt(page, 79, [[0.5, 0.45], onInk, [0.5, 0.9]]);
  expect(slide).toEqual(SLIDE);
  expect(red?.[0]).toBeGreaterThan(150);
  expect(red?.[2]).toBeLessThan(80);
  expect(paper?.[0]).toBeGreaterThan(200);
  expect(paper?.[2]).toBeGreaterThan(200);
});

test('an overview of a hundred slides draws one picture at a time and holds none afterwards', async ({
  page,
}) => {
  await open(page, '?slides=100');
  await quiet(page);
  const held = await page.evaluate(() => window.bench?.engine.info().backdropBytes ?? 0);
  const result = await page.evaluate(async () => {
    const bench = window.bench;
    if (!bench?.slides) return undefined;
    bench.slides.calls.length = 0;
    bench.slides.peak = 0;
    bench.slides.delay = 2;
    // Every page at once, as the overview asks.
    const images = await Promise.all(bench.pages.map((id) => bench.engine.thumbnail(id, 288)));
    const sizes = images.map((image) => image.width);
    for (const image of images) if ('close' in image) image.close();
    return {
      thumbs: sizes.length,
      widest: Math.max(...bench.slides.calls.map((c) => c.width)),
      calls: bench.slides.calls.length,
      peak: bench.slides.peak,
      held: bench.engine.info().backdropBytes,
    };
  });
  expect(result?.thumbs).toBe(100);
  // One picture per slide the renderer did not have, each as wide as the thumbnail shows it.
  expect(result?.calls).toBeGreaterThan(90);
  expect(result?.calls).toBeLessThanOrEqual(100);
  expect(result?.widest).toBe(288);
  expect(result?.peak).toBe(1);
  // Nothing of it stays with the renderer: what it holds is what the view needs, as before.
  expect(result?.held).toBe(held);
});

test('no picture for a thumbnail starts while the pen is down', async ({ page }) => {
  await open(page, '?slides=40');
  await page.waitForFunction(
    () => window.bench?.slides?.running === 0 && (window.bench.engine.info().backdrops ?? 0) > 0,
  );
  await page.evaluate(() => {
    const bench = window.bench;
    if (!bench?.slides) return;
    bench.slides.calls.length = 0;
    bench.slides.delay = 30;
    // Slides 20 to 30 are far from the view. Nobody waits for them here.
    for (const id of bench.pages.slice(20, 30)) void bench.engine.thumbnail(id, 288);
  });
  // A stroke of half a second while the thumbnails are painted.
  const id = nextPointer++;
  await pen(page, id, { down: [300, 300], moves: line(300, 300, 500, 320, 30) });
  const during = await page.evaluate(() => window.bench?.slides?.calls.length ?? 0);
  await pen(page, id, { up: [500, 320] });
  await page.waitForFunction(() => (window.bench?.slides?.calls.length ?? 0) >= 10);
  const calls = await page.evaluate(() => window.bench?.slides?.calls ?? []);
  // The one that was on its way may end under the pen; none begins there.
  expect(calls.filter((c) => c.penDown)).toEqual([]);
  expect(during).toBeLessThan(10);
  expect(calls.length).toBe(10);
});

// ----- finding 8: a picture that started before the pen came down -----

test('a slide whose picture is on its way when the pen comes down arrives after the lift', async ({
  page,
}) => {
  await open(page, '?slides=3');
  await page.waitForFunction(
    () => window.bench?.slides?.running === 0 && (window.bench.engine.info().backdrops ?? 0) > 0,
  );
  const first = await page.evaluate(() => window.bench?.engine.info().backdrops ?? 0);
  // Scroll to a slide without a picture; it takes 400 ms, and the pen comes down meanwhile.
  await page.evaluate(() => {
    const bench = window.bench;
    if (bench?.slides) bench.slides.delay = 400;
  });
  await page.evaluate(() => {
    const bench = window.bench;
    if (!bench?.slides) return;
    bench.slides.calls.length = 0;
    bench.engine.setLayout(
      bench.pages.map((id, i) => ({
        id,
        top: i * (1414.29 + 24),
        height: 1414.29,
        backdrop: { key: `other#${i + 1}`, rect: { x: 0, y: 0, w: 1000, h: 750 } },
      })),
    );
  });
  // By its call and not by `running`: a picture of the slides before may still be on its way.
  await page.waitForFunction(() => (window.bench?.slides?.calls.length ?? 0) > 0);
  const id = nextPointer++;
  await pen(page, id, { down: [300, 300], moves: line(300, 300, 500, 300, 40) });
  // The picture is done by now (40 frames), but nothing reaches the renderer under the pen,
  // and no further picture was started.
  const down = await page.evaluate(() => ({
    held: window.bench?.engine.info().backdrops ?? 0,
    calls: window.bench?.slides?.calls.length ?? 0,
    running: window.bench?.slides?.running ?? 0,
  }));
  expect(down).toEqual({ held: 0, calls: 1, running: 0 });
  await pen(page, id, { up: [500, 300] });
  // After the lift it arrives, and the others follow.
  await page.waitForFunction((n) => (window.bench?.engine.info().backdrops ?? 0) >= n, first);
  expect(await page.evaluate(() => window.bench?.slides?.calls.filter((c) => c.penDown))).toEqual(
    [],
  );
});

// ----- finding 10: a slide that failed once -----

test('a slide whose picture failed for a passing reason is asked for again and arrives', async ({
  page,
}) => {
  await open(page, '?slides=1');
  await page.waitForFunction(() => window.bench?.engine.info().backdrops === 1);
  // Another deck on the same page; its first picture fails as a busy core fails.
  await page.evaluate(() => {
    const bench = window.bench;
    if (!bench?.slides) return;
    bench.slides.calls.length = 0;
    bench.slides.fail.set('late#1', 'once');
    bench.engine.setLayout(
      bench.pages.map((id, i) => ({
        id,
        top: i * (1414.29 + 24),
        height: 1414.29,
        ...(i === 0 ? { backdrop: { key: 'late#1', rect: { x: 0, y: 0, w: 1000, h: 750 } } } : {}),
      })),
    );
  });
  // Nobody scrolls, zooms or writes: the engine asks again by itself.
  await page.waitForFunction(() => window.bench?.engine.info().backdrops === 1, undefined, {
    timeout: 10_000,
  });
  const calls = await page.evaluate(() => window.bench?.slides?.calls.map((c) => c.key));
  expect(calls).toEqual(['late#1', 'late#1']);
});

test('of two slides that failed one after the other, each is asked for again', async ({ page }) => {
  await open(page, '?slides=2');
  await page.waitForFunction(() => window.bench?.engine.info().backdrops === 2);
  await page.evaluate(() => {
    const bench = window.bench;
    if (!bench?.slides) return;
    bench.slides.calls.length = 0;
    // The second fails 0.4 s after the first, so its turn comes later as well.
    bench.slides.delay = 400;
    bench.slides.fail.set('late#1', 'once');
    bench.slides.fail.set('late#2', 'once');
    bench.engine.setLayout(
      bench.pages.map((id, i) => ({
        id,
        top: i * (1414.29 + 24),
        height: 1414.29,
        ...(i < 2
          ? { backdrop: { key: `late#${i + 1}`, rect: { x: 0, y: 0, w: 1000, h: 750 } } }
          : {}),
      })),
    );
  });
  await page.waitForFunction(() => {
    const slides = window.bench?.slides;
    return slides?.calls.length === 2 && slides.running === 0;
  });
  // From now on they come at once: the first is there before the second may be asked for.
  await page.evaluate(() => {
    if (window.bench?.slides) window.bench.slides.delay = 0;
  });
  await page.waitForFunction(() => window.bench?.engine.info().backdrops === 2, undefined, {
    timeout: 10_000,
  });
  const calls = await page.evaluate(() => window.bench?.slides?.calls.map((c) => c.key));
  expect(calls).toEqual(['late#1', 'late#2', 'late#1', 'late#2']);
});

test('a slide that can never be drawn is asked for once, one that keeps failing ever more rarely', async ({
  page,
}) => {
  await open(page, '?slides=1');
  await page.waitForFunction(() => window.bench?.engine.info().backdrops === 1);
  const layout = (key: string) =>
    page.evaluate((k) => {
      const bench = window.bench;
      if (!bench?.slides) return;
      bench.slides.calls.length = 0;
      bench.engine.setLayout(
        bench.pages.map((id, i) => ({
          id,
          top: i * (1414.29 + 24),
          height: 1414.29,
          ...(i === 0 ? { backdrop: { key: k, rect: { x: 0, y: 0, w: 1000, h: 750 } } } : {}),
        })),
      );
    }, key);
  await page.evaluate(() => {
    window.bench?.slides?.fail.set('broken#1', 'permanent');
    window.bench?.slides?.fail.set('down#1', 'always');
  });
  await layout('broken#1');
  // Scrolling and zooming ask for the pictures again; the broken one stays away.
  for (let i = 0; i < 5; i++) {
    await page.evaluate((k) => window.bench?.engine.setZoom(1 + k * 0.1), i);
    await page.waitForTimeout(300);
  }
  expect(await page.evaluate(() => window.bench?.slides?.calls.length)).toBe(1);
  // A core that stays down: after 1 s, then 2 s. Three calls within 3.5 s, not one per scroll.
  await layout('down#1');
  for (let i = 0; i < 14; i++) {
    await page.evaluate((k) => window.bench?.engine.setZoom(1.5 + (k % 2) * 0.1), i);
    await page.waitForTimeout(250);
  }
  const calls = await page.evaluate(() => window.bench?.slides?.calls.length ?? 0);
  expect(calls).toBeGreaterThanOrEqual(2);
  expect(calls).toBeLessThanOrEqual(3);
});

// ----- finding 13: the memory of the slides -----

/**
 * Waits until no picture is on its way and none was asked for during 700 ms: the engine asks in
 * idle callbacks, which come 500 ms late at most.
 */
async function quiet(page: Page): Promise<void> {
  let last = -1;
  let since = Date.now();
  for (;;) {
    const now = await page.evaluate(() => {
      const slides = window.bench?.slides;
      return slides ? { calls: slides.calls.length, running: slides.running } : undefined;
    });
    if (!now) throw new Error('no slides on this bench page');
    if (now.running > 0 || now.calls !== last) {
      last = now.calls;
      since = Date.now();
    } else if (Date.now() - since >= 700) {
      return;
    }
    await page.waitForTimeout(50);
  }
}

/** Scrolls through the first `n` slides and notes the most bytes the pictures held. */
async function walk(page: Page, n: number): Promise<{ peak: number; widths: number[][] }> {
  let peak = 0;
  const widths: number[][] = [];
  for (let i = 0; i < n; i++) {
    await scrollTo(page, i, 0);
    await quiet(page);
    peak = Math.max(
      peak,
      await page.evaluate(() => window.bench?.engine.info().backdropBytes ?? 0),
    );
    // The widths last drawn for the slide in view and the one after it.
    widths.push(
      await page.evaluate((at) => {
        const calls = window.bench?.slides?.calls ?? [];
        const last = (k: number) =>
          calls.filter((c) => c.key === `deck#${k + 1}`).at(-1)?.width ?? 0;
        return [last(at), last(at + 1)];
      }, i),
    );
  }
  return { peak, widths };
}

test('a walk through a hundred slides stays inside the byte budget with sharp neighbours', async ({
  page,
}) => {
  // 1280 x 800 @1: a slide is 1248 x 936 px, 4.5 MiB. Six of them were kept, whatever their
  // size; now as many as 128 MiB hold.
  await open(page, '?slides=100');
  const { peak, widths } = await walk(page, 30);
  expect(peak).toBeLessThanOrEqual(128 * MIB);
  expect(peak).toBeGreaterThan(0);
  // The slide in view and the next one: at the full width of the page on screen.
  for (const [view, next] of widths) {
    expect(view).toBe(1248);
    expect(next).toBe(1248);
  }
  const info = await page.evaluate(() => window.bench?.engine.info());
  // More than the six pictures of before fit: going back a few slides needs no new picture.
  expect(info?.backdrops).toBeGreaterThan(6);
});

test('with a small budget the slide in view stays sharp and its neighbours get narrower pictures', async ({
  page,
}) => {
  // 6 MiB: one slide at full width (4.5 MiB) and a rest for the ones beside it.
  await open(page, '?slides=100&budget=6');
  const { peak, widths } = await walk(page, 12);
  // The slide in view at full width, the two beside it in what is left or at the least width.
  const least = 256 * 192 * 4;
  expect(peak).toBeLessThanOrEqual(6 * MIB + least);
  for (const [view] of widths) expect(view).toBe(1248);
  const info = await page.evaluate(() => window.bench?.engine.info());
  expect(info?.backdrops).toBe(3);
});
