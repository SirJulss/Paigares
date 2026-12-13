// Regression tests of the engine in a real browser, for the findings of the Test 1 review
// (13 December 2026). Each test failed before its fix.

import { expect, test, type Page } from '@playwright/test';
import type { Bench } from './main';

declare global {
  interface Window {
    bench?: Bench;
    benchError?: string;
  }
}

const A4_HEIGHT = 1414;
const GAP = 24;

async function open(page: Page, query = ''): Promise<void> {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  await page.goto(`/${query}`);
  await page.waitForFunction(() => window.bench !== undefined || window.benchError !== undefined);
  expect(await page.evaluate(() => window.benchError)).toBeUndefined();
  await page.waitForFunction(() => (window.bench?.engine.info().tiles ?? 0) > 0);
  expect(errors).toEqual([]);
}

async function settle(page: Page): Promise<void> {
  await page.waitForFunction(() => window.bench?.engine.info().parked === 0);
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
}

/** One pen contact along `points` (client px), one event per animation frame. */
async function stroke(page: Page, points: [number, number][]): Promise<void> {
  await page.evaluate(async (list) => {
    const host = document.getElementById('host') as HTMLElement;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    const pointerId = Math.floor(performance.now()) + 5000;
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
    host.dispatchEvent(event('pointerdown', list[0] as [number, number], 1));
    for (const p of list.slice(1)) {
      await frame();
      host.dispatchEvent(event('pointermove', p, 1));
    }
    host.dispatchEvent(event('pointerup', list[list.length - 1] as [number, number], 0));
    await frame();
  }, points);
}

function line(x0: number, y0: number, x1: number, y1: number, n = 12): [number, number][] {
  return Array.from({ length: n + 1 }, (_, i) => [
    x0 + ((x1 - x0) * i) / n,
    y0 + ((y1 - y0) * i) / n,
  ]);
}

const box = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [
  ...line(x0, y0, x1, y0, 8),
  ...line(x1, y0, x1, y1, 4),
  ...line(x1, y1, x0, y1, 8),
  ...line(x0, y1, x0, y0, 4),
];

const counts = (page: Page) =>
  page.evaluate(() => {
    const bench = window.bench;
    return bench ? bench.pages.map((id) => bench.engine.strokeCount(id)) : [];
  });

test('a stroke written before anyone listens reaches the first listener and survives the page load', async ({
  page,
}) => {
  await open(page, '?listen=late&penSeen=0');
  // The editor is still loading the ink of the lecture: no listener yet, but the pen writes.
  await stroke(page, line(300, 300, 500, 300));
  await stroke(page, line(300, 360, 500, 360));
  await settle(page);
  expect(await counts(page)).toEqual([2, 0, 0]);
  expect(await page.evaluate(() => window.bench?.ops.length)).toBe(0);

  // The ink of the page arrives from the core, which knows neither stroke.
  await page.evaluate(() => {
    const bench = window.bench;
    if (bench) bench.engine.setPageInk(bench.pages[0] ?? '', []);
  });
  expect(await counts(page)).toEqual([2, 0, 0]);

  // Now the editor listens: both strokes arrive, in order, and so does the first pen contact.
  await page.evaluate(() => window.bench?.listen());
  const ops = await page.evaluate(() => window.bench?.ops ?? []);
  expect(ops.map((o) => o.type)).toEqual(['add', 'add']);
  expect(ops.every((o) => o.type === 'add' && o.records.length === 1)).toBe(true);
  expect(await page.evaluate(() => window.bench?.events)).toContain('penSeen');

  // Delivered once: a later load replaces the page as before, and nothing is sent again.
  await page.evaluate(() => {
    const bench = window.bench;
    if (bench) bench.engine.setPageInk(bench.pages[0] ?? '', []);
  });
  expect(await counts(page)).toEqual([0, 0, 0]);
  await stroke(page, line(300, 420, 500, 420));
  expect(await page.evaluate(() => window.bench?.ops.length)).toBe(3);
});

test('ink loaded from the core leaves the strokes the editor names as the engine shows them', async ({
  page,
}) => {
  await open(page);
  // The editor listens, so the engine holds nothing back. It wrote two strokes.
  await stroke(page, line(300, 300, 500, 300));
  await stroke(page, line(300, 360, 500, 360));
  await settle(page);
  expect(await counts(page)).toEqual([2, 0, 0]);

  // An `ink.page` answer that left the core before the second stroke arrived there knows
  // only the first. The editor names the second as not answered yet: it stays on the page.
  const after = await page.evaluate(() => {
    const bench = window.bench;
    if (!bench) return undefined;
    const [first, second] = bench.ops.flatMap((op) => (op.type === 'add' ? op.records : []));
    if (!first || !second) return undefined;
    const pageId = bench.pages[0] ?? '';
    const out: number[] = [];
    bench.engine.setPageInk(pageId, [first], new Set([second.id]));
    out.push(bench.engine.strokeCount(pageId));
    // The same holds the other way round: an erase the core has not answered yet. The answer
    // still lists the stroke, and it does not come back.
    bench.engine.applyInk(pageId, { remove: [second.id] });
    bench.engine.setPageInk(pageId, [first, second], [second.id]);
    out.push(bench.engine.strokeCount(pageId));
    // Without a name the answer replaces the page, as before.
    bench.engine.setPageInk(pageId, [second]);
    out.push(bench.engine.strokeCount(pageId));
    bench.engine.setPageInk(pageId, []);
    out.push(bench.engine.strokeCount(pageId));
    return out;
  });
  expect(after).toEqual([2, 1, 1, 0]);
});

/** Scrolls to the foot of page 1, writes a stroke there and selects it with the lasso. */
async function selectAtFootOfPageOne(page: Page): Promise<{ dy: number; x: number; y: number }> {
  await page.evaluate((y) => {
    const bench = window.bench;
    if (bench) bench.engine.scrollTo(bench.pages[0] ?? '', y);
  }, A4_HEIGHT - 300);
  await stroke(page, line(300, 150, 420, 150));
  await settle(page);
  await page.evaluate(() => window.bench?.engine.setTool({ kind: 'lasso' }));
  await stroke(page, box(280, 130, 440, 170));
  const selection = await page.evaluate(() => window.bench?.engine.selection());
  expect(selection?.ids).toHaveLength(1);
  if (!selection) throw new Error('no selection');
  // From the selection's box in units and in px: how far to drag so that its centre lands
  // 200 units below the top of page 2.
  const scale = selection.rect.width / selection.bounds.w;
  const centre = selection.bounds.y + selection.bounds.h / 2;
  const dy = (A4_HEIGHT + GAP + 200 - centre) * scale;
  return {
    dy,
    x: selection.rect.x + selection.rect.width / 2,
    y: selection.rect.y + selection.rect.height / 2,
  };
}

test('a selection dragged onto a page the core does not have yet is added there and erased here', async ({
  page,
}) => {
  await open(page);
  const { dy, x, y } = await selectAtFootOfPageOne(page);
  const hostTop = await page.evaluate(
    () => document.getElementById('host')?.getBoundingClientRect().top ?? 0,
  );
  expect(y + hostTop + dy).toBeLessThan(780);
  const before = await page.evaluate(() => window.bench?.ops.length ?? 0);
  await stroke(page, line(x, y + hostTop, x, y + hostTop + dy, 16));
  await settle(page);

  // Page 2 is the editor's stand-in for the next page: no `ink.move_to_page` can reach it.
  const ops = await page.evaluate((n) => window.bench?.ops.slice(n) ?? [], before);
  expect(ops.map((o) => o.type)).toEqual(['add', 'erase']);
  const [add, erase] = ops;
  const pages = await page.evaluate(() => window.bench?.pages ?? []);
  expect(add?.type === 'add' && add.page).toBe(pages[1]);
  expect(erase?.type === 'erase' && erase.page).toBe(pages[0]);
  expect(erase?.type === 'erase' && [erase.pieces.length, erase.parents.length]).toEqual([0, 0]);
  // The copy has its own id and carries the transform into the new page's coordinates.
  const first = await page.evaluate(() => window.bench?.ops[0]);
  const written = first?.type === 'add' ? first.records[0]?.id : undefined;
  expect(erase?.type === 'erase' && erase.remove).toEqual([written]);
  const record = add?.type === 'add' ? add.records[0] : undefined;
  expect(record?.id).not.toBe(written);
  expect(record?.xf?.[5]).toBeLessThan(0);
  // The engine shows what the two calls leave in the core: one stroke, on page 2, selected.
  expect(await counts(page)).toEqual([0, 1, 0]);
  const selection = await page.evaluate(() => window.bench?.engine.selection());
  expect(selection?.page).toBe(pages[1]);
  expect(selection?.ids).toEqual([record?.id]);
});

test('a selection dragged onto a page the core has is moved in one operation', async ({ page }) => {
  await open(page);
  // Page 2 came from the core (its ink was loaded, there was none).
  await page.evaluate(() => {
    const bench = window.bench;
    if (bench) bench.engine.setPageInk(bench.pages[1] ?? '', []);
  });
  const { dy, x, y } = await selectAtFootOfPageOne(page);
  const hostTop = await page.evaluate(
    () => document.getElementById('host')?.getBoundingClientRect().top ?? 0,
  );
  const before = await page.evaluate(() => window.bench?.ops.length ?? 0);
  await stroke(page, line(x, y + hostTop, x, y + hostTop + dy, 16));
  await settle(page);
  const ops = await page.evaluate((n) => window.bench?.ops.slice(n) ?? [], before);
  expect(ops.map((o) => o.type)).toEqual(['move']);
  expect(await counts(page)).toEqual([0, 1, 0]);
});

test('the same layout again sends nothing to the renderer', async ({ page }) => {
  await open(page);
  await stroke(page, line(300, 300, 500, 300));
  await settle(page);
  const result = await page.evaluate(
    ([height, gap]) => {
      const bench = window.bench;
      if (!bench) return undefined;
      const layout = (extra: number) =>
        bench.pages.map((id, i) => ({
          id,
          top: i * (height + gap),
          height: height + (i === 2 ? extra : 0),
        }));
      bench.engine.setLayout(layout(0));
      const start = bench.engine.info().rev;
      // What the editor does after every stroke: the page list again, unchanged.
      for (let i = 0; i < 10; i++) bench.engine.setLayout(layout(0));
      const same = bench.engine.info().rev;
      bench.engine.setLayout(layout(100));
      return { start, same, changed: bench.engine.info().rev };
    },
    [A4_HEIGHT, GAP] as const,
  );
  expect(result?.same).toBe(result?.start);
  expect(result?.changed).toBeGreaterThan(result?.start ?? 0);
});
