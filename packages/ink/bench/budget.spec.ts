// Budget rows 1, 2 and 12 of the plan ("Performance-Budgets"), measured in Chromium with
// synthetic pen events, and a walk through the engine in a real browser: write, erase, lasso,
// zoom, with tiles from the worker and from the main thread.
//
// | Row | Measure | Budget |
// | --- | --- | --- |
// | 1 | The app's share per pen event | p95 ≤ 4 ms, p99 ≤ 8 ms |
// | 2 | First point | ≤ 2 frames |
// | 12 | Energy | no timer or animation frame from 1 s after the last input |
//
// The numbers are printed and attached to the test as `budget.json`.

import { expect, test, type Page } from '@playwright/test';
import type { Bench } from './main';

declare global {
  interface Window {
    bench?: Bench;
    benchError?: string;
    __wakeups: { timeout: number; interval: number; frame: number; idle: number };
  }
}

async function open(page: Page, query = ''): Promise<void> {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await page.goto(`/${query}`);
  await page.waitForFunction(() => window.bench !== undefined || window.benchError !== undefined);
  expect(await page.evaluate(() => window.benchError)).toBeUndefined();
  // Wait for the first tiles: the page is ready to write on.
  await page.waitForFunction(() => (window.bench?.engine.info().tiles ?? 0) > 0);
  await settle(page);
  expect(errors).toEqual([]);
}

/** Waits until every finished stroke has left the live layer for its tile. */
async function settle(page: Page): Promise<void> {
  await page.waitForFunction(() => window.bench?.engine.info().parked === 0);
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
}

/** Whether the screen shows ink (a dark pixel) within 3 px of a point. */
async function inkAt(page: Page, x: number, y: number): Promise<boolean> {
  const shot = await page.screenshot({ clip: { x: x - 3, y: y - 3, width: 7, height: 7 } });
  return page.evaluate(async (base64) => {
    const image = await createImageBitmap(
      await (await fetch(`data:image/png;base64,${base64}`)).blob(),
    );
    const canvas = new OffscreenCanvas(image.width, image.height);
    const ctx = canvas.getContext('2d');
    if (!ctx) return false;
    ctx.drawImage(image, 0, 0);
    const data = ctx.getImageData(0, 0, image.width, image.height).data;
    for (let i = 0; i < data.length; i += 4) {
      if ((data[i] ?? 255) < 90 && (data[i + 1] ?? 255) < 90 && (data[i + 2] ?? 255) < 110)
        return true;
    }
    return false;
  }, shot.toString('base64'));
}

interface StrokeSpec {
  points: [number, number][];
  /** `pointerType` and the buttons held while it touches. */
  type?: 'pen' | 'touch' | 'mouse';
  buttons?: number;
  /** One event per animation frame, like a real pen; otherwise as fast as the page takes them. */
  paced?: boolean;
  /** Samples per event (coalesced). */
  coalesce?: number;
}

/** Writes strokes with synthetic pointer events on the host. */
async function write(page: Page, strokes: StrokeSpec[]): Promise<void> {
  await page.evaluate(async (list) => {
    const host = document.getElementById('host') as HTMLElement;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    let pointerId = Math.floor(performance.now()) + 1000;
    for (const stroke of list) {
      pointerId += 1;
      const type = stroke.type ?? 'pen';
      const buttons = stroke.buttons ?? 1;
      const event = (
        name: string,
        [x, y]: [number, number],
        held: number,
        more?: PointerEventInit,
      ) =>
        new PointerEvent(name, {
          pointerId,
          pointerType: type,
          clientX: x,
          clientY: y,
          pressure: held ? 0.25 + 0.5 * Math.abs(Math.sin(x / 37)) : 0,
          buttons: held,
          button: name === 'pointermove' ? -1 : held === 2 ? 2 : 0,
          bubbles: true,
          cancelable: true,
          ...more,
        });
      const per = stroke.coalesce ?? 1;
      const first = stroke.points[0] as [number, number];
      host.dispatchEvent(event('pointerdown', first, buttons));
      for (let i = 1; i < stroke.points.length; i += per) {
        const group = stroke.points.slice(i, i + per);
        const last = group[group.length - 1] as [number, number];
        if (stroke.paced) await frame();
        host.dispatchEvent(
          event('pointermove', last, buttons, {
            coalescedEvents: group.map((p) => event('pointermove', p, buttons)),
            predictedEvents: [event('pointermove', [last[0] + 2, last[1]], buttons)],
          }),
        );
      }
      host.dispatchEvent(
        event('pointerup', stroke.points[stroke.points.length - 1] as [number, number], 0),
      );
      if (stroke.paced) await frame();
    }
  }, strokes);
}

/** A line of handwriting-like loops from (x, y): `n` samples about 1.5 px apart. */
function scribble(x: number, y: number, n: number): [number, number][] {
  return Array.from({ length: n }, (_, i) => [
    x + i * 1.5 + 6 * Math.sin(i / 3),
    y + 9 * Math.sin(i / 2.2),
  ]);
}

function line(x0: number, y0: number, x1: number, y1: number, n = 20): [number, number][] {
  return Array.from({ length: n + 1 }, (_, i) => [
    x0 + ((x1 - x0) * i) / n,
    y0 + ((y1 - y0) * i) / n,
  ]);
}

test('budget row 1: the share of the app per pen event', async ({ page }, testInfo) => {
  // A page that already holds 400 strokes, like the end of a lecture.
  await open(page, '?strokes=400');
  await settle(page);
  expect(
    await page.evaluate(() => window.bench?.engine.strokeCount(window.bench.pages[0] ?? '')),
  ).toBe(400);

  // 16 strokes of 320 samples, 4 samples per event, one event per frame: 1,296 pen events.
  const strokes: StrokeSpec[] = Array.from({ length: 16 }, (_, i) => ({
    points: scribble(120 + (i % 2) * 520, 520 + Math.floor(i / 2) * 30, 320),
    paced: true,
    coalesce: 4,
  }));
  await page.evaluate(() => window.bench?.engine.resetPenStats());
  await write(page, strokes);
  const paced = await page.evaluate(() => window.bench?.engine.penStats());
  await settle(page);

  // The same again as fast as the page takes the events: nothing waits for a frame.
  await page.evaluate(() => window.bench?.engine.resetPenStats());
  await write(
    page,
    strokes.map((s) => ({
      ...s,
      paced: false,
      points: s.points.map(([x, y]) => [x, y + 250] as [number, number]),
    })),
  );
  const burst = await page.evaluate(() => window.bench?.engine.penStats());
  await settle(page);

  const info = await page.evaluate(() => window.bench?.engine.info());
  const report = { row: 1, budget: { p95: 4, p99: 8 }, paced, burst, info };
  console.log(JSON.stringify(report));
  await testInfo.attach('budget.json', {
    body: JSON.stringify(report, null, 2),
    contentType: 'application/json',
  });

  expect(paced?.events).toBeGreaterThanOrEqual(1200);
  for (const stats of [paced, burst]) {
    expect(stats?.p95).toBeLessThanOrEqual(4);
    expect(stats?.p99).toBeLessThanOrEqual(8);
  }
  // Every stroke reached the editor as one operation and is in its tile.
  expect(await page.evaluate(() => window.bench?.ops.length)).toBe(32);
  expect(info?.parked).toBe(0);
});

test('budget row 2: the first point shows within 2 frames', async ({ page }, testInfo) => {
  await open(page, '?strokes=400');
  const frames = await page.evaluate(async () => {
    const host = document.getElementById('host') as HTMLElement;
    const live = host.querySelectorAll('canvas');
    // The live layer is the first of the two canvases that cover the host.
    const canvas = [...live].find((c) => c.style.width === '100%') as HTMLCanvasElement;
    const ctx = canvas.getContext('2d') as CanvasRenderingContext2D;
    const dpr = devicePixelRatio;
    const inked = (x: number, y: number) => {
      const data = ctx.getImageData(Math.round(x * dpr) - 2, Math.round(y * dpr) - 2, 5, 5).data;
      for (let i = 3; i < data.length; i += 4) if ((data[i] ?? 0) > 0) return true;
      return false;
    };
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    const results: { frames: number; ms: number }[] = [];
    for (let i = 0; i < 40; i++) {
      const x = 150 + (i % 10) * 90;
      const y = 600 + Math.floor(i / 10) * 40;
      const pointerId = 5000 + i;
      await frame();
      const start = performance.now();
      host.dispatchEvent(
        new PointerEvent('pointerdown', {
          pointerId,
          pointerType: 'pen',
          clientX: x,
          clientY: y,
          pressure: 0.5,
          buttons: 1,
          bubbles: true,
          cancelable: true,
        }),
      );
      // The time until the point is on the canvas, then the frames until it can be seen.
      const ms = inked(x, y) ? performance.now() - start : Number.NaN;
      let count = 0;
      while (count < 10) {
        await frame();
        count += 1;
        if (inked(x, y)) break;
      }
      results.push({ frames: count, ms });
      host.dispatchEvent(
        new PointerEvent('pointerup', {
          pointerId,
          pointerType: 'pen',
          clientX: x,
          clientY: y,
          bubbles: true,
        }),
      );
    }
    return results;
  });
  const worst = Math.max(...frames.map((f) => f.frames));
  const drawn = frames.map((f) => f.ms).sort((a, b) => a - b);
  const report = {
    row: 2,
    budget: { frames: 2 },
    points: frames.length,
    worstFrames: worst,
    drawnInHandlerMs: { median: drawn[Math.floor(drawn.length / 2)], max: drawn[drawn.length - 1] },
  };
  console.log(JSON.stringify(report));
  await testInfo.attach('budget.json', {
    body: JSON.stringify(report, null, 2),
    contentType: 'application/json',
  });
  // The point is drawn inside the event handler, so it is on screen with the next frame.
  expect(frames.every((f) => Number.isFinite(f.ms))).toBe(true);
  expect(worst).toBeLessThanOrEqual(2);
});

test('budget row 12: no timer and no animation frame while idle', async ({ page }, testInfo) => {
  await open(page);
  await write(page, [{ points: scribble(200, 300, 60), paced: true }]);
  await settle(page);
  // Zoom, so the 150 ms repaint timer has run and is over.
  await page.mouse.move(600, 400);
  await page.keyboard.down('Control');
  await page.mouse.wheel(0, -200);
  await page.keyboard.up('Control');
  await page.waitForTimeout(1000);
  const before = await page.evaluate(() => ({ ...window.__wakeups }));
  await page.waitForTimeout(3000);
  const after = await page.evaluate(() => ({ ...window.__wakeups }));
  const report = {
    row: 12,
    budget: { wakeups: 0 },
    seconds: 3,
    wakeups: {
      timeout: after.timeout - before.timeout,
      interval: after.interval - before.interval,
      frame: after.frame - before.frame,
      idle: after.idle - before.idle,
    },
  };
  console.log(JSON.stringify(report));
  await testInfo.attach('budget.json', {
    body: JSON.stringify(report, null, 2),
    contentType: 'application/json',
  });
  expect(report.wakeups).toEqual({ timeout: 0, interval: 0, frame: 0, idle: 0 });
});

for (const renderer of ['worker', 'main'] as const) {
  test(`write, erase, lasso and zoom with tiles from the ${renderer}`, async ({ page }) => {
    await open(page, `?renderer=${renderer}`);
    const info = () => page.evaluate(() => window.bench?.engine.info());
    expect((await info())?.renderer).toBe(renderer);

    // Three strokes: two lines and a scribble.
    await write(page, [
      { points: line(300, 300, 500, 300), paced: true },
      { points: line(300, 360, 500, 360), paced: true },
      { points: scribble(300, 420, 80), paced: true, coalesce: 3 },
    ]);
    await settle(page);
    expect(await page.evaluate(() => window.bench?.ops.map((o) => o.type))).toEqual([
      'add',
      'add',
      'add',
    ]);
    expect(await page.evaluate(() => window.bench?.events)).toEqual([
      'down',
      'up',
      'down',
      'up',
      'down',
      'up',
    ]);
    expect((await info())?.parked).toBe(0);
    expect(await inkAt(page, 400, 300)).toBe(true);
    expect(await inkAt(page, 400, 360)).toBe(true);
    expect(await inkAt(page, 400, 330)).toBe(false);

    // The barrel button erases whole strokes: a sweep across the first line.
    await write(page, [{ points: line(400, 280, 400, 320), buttons: 2, paced: true }]);
    await settle(page);
    const erased = await page.evaluate(() => window.bench?.ops[3]);
    expect(erased).toMatchObject({ type: 'erase', pieces: [], parents: [] });
    expect(erased?.type === 'erase' && erased.remove).toHaveLength(1);
    expect(await inkAt(page, 400, 300)).toBe(false);
    expect(await inkAt(page, 400, 360)).toBe(true);

    // The precise eraser cuts the second line in two.
    await page.evaluate(() => {
      window.bench?.engine.setEraser({ mode: 'precise', size: 'medium' });
      window.bench?.engine.setTool({ kind: 'eraser' });
    });
    await write(page, [{ points: line(400, 345, 400, 375), paced: true }]);
    await settle(page);
    const cut = await page.evaluate(() => window.bench?.ops[4]);
    expect(cut?.type === 'erase' && cut.remove).toHaveLength(1);
    expect(cut?.type === 'erase' && cut.pieces).toHaveLength(2);
    expect(cut?.type === 'erase' && cut.parents).toEqual(
      cut?.type === 'erase' ? [cut.remove[0], cut.remove[0]] : [],
    );
    expect(await inkAt(page, 400, 360)).toBe(false);
    expect(await inkAt(page, 320, 360)).toBe(true);
    expect(await inkAt(page, 480, 360)).toBe(true);

    // The lasso takes the left piece and moves it down by 60 px.
    await page.evaluate(() => window.bench?.engine.setTool({ kind: 'lasso' }));
    await write(page, [
      {
        points: [
          ...line(280, 340, 390, 340, 10),
          ...line(390, 340, 390, 380, 5),
          ...line(390, 380, 280, 380, 10),
          ...line(280, 380, 280, 340, 5),
        ],
        paced: true,
      },
    ]);
    const selection = await page.evaluate(() => window.bench?.engine.selection());
    expect(selection?.ids).toHaveLength(1);
    expect(selection?.rect.x).toBeGreaterThan(280);
    expect(selection?.rect.y).toBeGreaterThan(340);
    await settle(page);
    // The selected stroke is drawn by the overlay now, still in its place.
    expect(await inkAt(page, 320, 360)).toBe(true);
    await write(page, [{ points: line(320, 360, 320, 420), paced: true }]);
    await settle(page);
    const moved = await page.evaluate(() => window.bench?.ops[5]);
    expect(moved?.type).toBe('transform');
    expect(moved?.type === 'transform' && moved.matrix[5]).toBeGreaterThan(40);
    expect(await inkAt(page, 320, 360)).toBe(false);
    expect(await inkAt(page, 320, 420)).toBe(true);

    // Recolour, copy, paste and delete through the selection commands.
    await page.evaluate(() => {
      const bench = window.bench;
      if (!bench) return;
      bench.engine.recolourSelection({ ink: 'red' });
      const copy = bench.engine.copySelection();
      bench.engine.paste(bench.pages[0] ?? '', copy);
      bench.engine.deleteSelection();
    });
    expect(await page.evaluate(() => window.bench?.ops.slice(6).map((o) => o.type))).toEqual([
      'restyle',
      'add',
      'erase',
    ]);
    await settle(page);

    // Back to a pen: the selection ends, and zooming keeps the ink sharp and in place.
    await page.evaluate(() =>
      window.bench?.engine.setTool({
        kind: 'pen',
        pen: { tool: 'fountain', colour: { ink: 'ink' }, width: 230 },
      }),
    );
    expect(await page.evaluate(() => window.bench?.engine.selection())).toBeNull();
    const zoomBefore = await page.evaluate(() => window.bench?.engine.viewport().zoom ?? 0);
    await page.evaluate(() =>
      window.bench?.engine.setZoom((window.bench?.engine.viewport().zoom ?? 1) * 1.5, 480, 360),
    );
    await page.waitForTimeout(400);
    await settle(page);
    expect(await page.evaluate(() => window.bench?.engine.viewport().zoom)).toBeCloseTo(
      zoomBefore * 1.5,
      5,
    );
    // The right piece of the second line sat at x 440 to 500; the zoom was around (480, 360).
    expect(await inkAt(page, 480, 360)).toBe(true);

    // A thumbnail of the first page for the page overview.
    const thumb = await page.evaluate(async () => {
      const bench = window.bench;
      if (!bench) return undefined;
      const image = await bench.engine.thumbnail(bench.pages[0] ?? '', 240);
      return { width: image.width, height: image.height };
    });
    expect(thumb).toEqual({ width: 240, height: 339 });
  });
}

test('no DOM write while the pen is down: writing, erasing, lasso and dragging a selection', async ({
  page,
}) => {
  await open(page, '?strokes=60');
  const counts = await page.evaluate(async () => {
    const bench = window.bench;
    const host = document.getElementById('host') as HTMLElement;
    if (!bench) return undefined;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    let seen = 0;
    const observer = new MutationObserver((records) => {
      seen += records.length;
    });
    const watch = { attributes: true, childList: true, characterData: true, subtree: true };
    let pointerId = 7000;
    /** A contact along `points`; returns the DOM mutations between pen-down and pen-up. */
    const contact = async (points: [number, number][], buttons = 1): Promise<number> => {
      pointerId += 1;
      const event = (name: string, [x, y]: [number, number], held: number) =>
        new PointerEvent(name, {
          pointerId,
          pointerType: 'pen',
          clientX: x,
          clientY: y,
          pressure: held ? 0.5 : 0,
          buttons: held,
          bubbles: true,
          cancelable: true,
        });
      observer.observe(document.documentElement, watch);
      seen = 0;
      host.dispatchEvent(event('pointerdown', points[0] as [number, number], buttons));
      for (const p of points.slice(1)) {
        await frame();
        host.dispatchEvent(event('pointermove', p, buttons));
      }
      // Tiles painted for an eraser arrive while the pen is still down.
      await frame();
      await frame();
      seen += observer.takeRecords().length;
      const whileDown = seen;
      observer.disconnect();
      host.dispatchEvent(event('pointerup', points[points.length - 1] as [number, number], 0));
      await frame();
      return whileDown;
    };
    const across = (x0: number, y0: number, x1: number, y1: number): [number, number][] =>
      Array.from({ length: 31 }, (_, i) => [x0 + ((x1 - x0) * i) / 30, y0 + ((y1 - y0) * i) / 30]);

    const writing = await contact(across(200, 400, 500, 420));
    const erasing = await contact(across(100, 20, 900, 60), 2);
    bench.engine.setEraser({ mode: 'precise', size: 'large' });
    const cutting = await contact(across(100, 80, 900, 90), 2);
    bench.engine.setTool({ kind: 'lasso' });
    const lasso = await contact([
      ...across(150, 380, 550, 380),
      ...across(550, 380, 550, 440),
      ...across(550, 440, 150, 440),
      ...across(150, 440, 150, 380),
    ]);
    const selected = bench.engine.selection()?.ids.length ?? 0;
    const dragging = await contact(across(350, 410, 420, 520));
    return {
      writing,
      erasing,
      cutting,
      lasso,
      dragging,
      selected,
      ops: bench.ops.map((o) => o.type),
    };
  });
  expect(counts).toEqual({
    writing: 0,
    erasing: 0,
    cutting: 0,
    lasso: 0,
    dragging: 0,
    selected: 1,
    ops: ['add', 'erase', 'erase', 'transform'],
  });
});

test('fingers: two-finger tap undoes, one finger scrolls after a pen was seen', async ({
  page,
}) => {
  await open(page);
  // Off by default (UX-2FTAP).
  await page.evaluate(() =>
    window.bench?.engine.setInput({ gestures: { two_finger_undo: true, barrel_erase: true } }),
  );
  const before = await page.evaluate(() => window.bench?.engine.viewport().column.y ?? 0);
  await page.evaluate(async () => {
    const host = document.getElementById('host') as HTMLElement;
    const touch = (name: string, id: number, x: number, y: number) =>
      host.dispatchEvent(
        new PointerEvent(name, {
          pointerId: id,
          pointerType: 'touch',
          clientX: x,
          clientY: y,
          buttons: name === 'pointerup' ? 0 : 1,
          width: 20,
          height: 20,
          bubbles: true,
          cancelable: true,
        }),
      );
    // A tap with two fingers.
    touch('pointerdown', 1, 300, 300);
    touch('pointerdown', 2, 360, 300);
    touch('pointerup', 1, 300, 300);
    touch('pointerup', 2, 360, 300);
    // One finger drags the page up by 100 px.
    touch('pointerdown', 3, 400, 500);
    for (let y = 490; y >= 400; y -= 10) touch('pointermove', 3, 400, y);
    touch('pointerup', 3, 400, 400);
  });
  expect(await page.evaluate(() => window.bench?.events)).toEqual(['undo']);
  expect(await page.evaluate(() => window.bench?.ops.length)).toBe(0);
  const after = await page.evaluate(() => window.bench?.engine.viewport().column.y ?? 0);
  const zoom = await page.evaluate(() => window.bench?.engine.viewport().zoom ?? 1);
  // 90 px of drag after the 10 px slop, in units at this zoom.
  expect(after - before).toBeCloseTo(90 / (zoom * 0.79370079), 0);
});
