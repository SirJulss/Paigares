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

// ----- a contact that never ends (rework of 13 December 2026) -----
//
// WebKitWebDriver's pen sends a `pointerdown` and its moves but never a `pointerup`. Before the
// fix the engine then stayed pen-down for good: no `op`, no `pen {down: false}`, every later
// press of that pointer ignored, and the capture kept the rest of the app from its clicks.

const STUCK = 7001;

/** A pen goes down at the first point, moves along the others and does not lift. */
async function press(page: Page, points: [number, number][], pointerId = STUCK): Promise<void> {
  await page.evaluate(
    async ([list, id]) => {
      const host = document.getElementById('host') as HTMLElement;
      const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
      const event = (name: string, [x, y]: [number, number]) =>
        new PointerEvent(name, {
          pointerId: id,
          pointerType: 'pen',
          clientX: x,
          clientY: y,
          pressure: 0.5,
          buttons: 1,
          button: name === 'pointermove' ? -1 : 0,
          bubbles: true,
          cancelable: true,
        });
      host.dispatchEvent(event('pointerdown', list[0] as [number, number]));
      for (const p of list.slice(1)) {
        await frame();
        host.dispatchEvent(event('pointermove', p));
      }
      await frame();
    },
    [points, pointerId] as const,
  );
}

const state = (page: Page) =>
  page.evaluate(() => {
    const bench = window.bench;
    if (!bench) throw new Error('no bench');
    return {
      events: bench.events.filter((e) => e === 'down' || e === 'up'),
      ops: bench.ops.map((op) => (op.type === 'add' ? `add ${op.records.length}` : op.type)),
      strokes: bench.engine.strokeCount(bench.pages[0] ?? ''),
    };
  });

/** What ends a contact whose lift never arrives, each run inside the page. */
const ENDERS: Record<string, (id: number) => void> = {
  'the window loses the focus': () => window.dispatchEvent(new Event('blur')),
  'the page is hidden': () => {
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true });
  },
  'its pointer capture is lost': (id) =>
    document
      .getElementById('host')
      ?.dispatchEvent(new PointerEvent('lostpointercapture', { pointerId: id, bubbles: true })),
  'the system cancels it': (id) =>
    document
      .getElementById('host')
      ?.dispatchEvent(
        new PointerEvent('pointercancel', { pointerId: id, pointerType: 'pen', bubbles: true }),
      ),
  'another pointer goes down somewhere in the window': () =>
    document.body.dispatchEvent(
      new PointerEvent('pointerdown', {
        pointerId: 1,
        pointerType: 'mouse',
        clientX: 5,
        clientY: 5,
        buttons: 1,
        bubbles: true,
      }),
    ),
  'the editor closes it': () => window.bench?.engine.finishStroke(),
};

for (const [name, end] of Object.entries(ENDERS)) {
  test(`a contact that never lifts ends when ${name}, and its stroke is kept`, async ({ page }) => {
    await open(page);
    await press(page, line(300, 300, 500, 300));
    expect(await state(page)).toEqual({ events: ['down'], ops: [], strokes: 0 });

    await page.evaluate(`(${end.toString()})(${STUCK})`);
    expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });
    await settle(page);

    // The engine is not stuck: the next contact writes and is saved as well.
    await stroke(page, line(300, 360, 500, 360));
    await settle(page);
    expect(await state(page)).toEqual({
      events: ['down', 'up', 'down', 'up'],
      ops: ['add 1', 'add 1'],
      strokes: 2,
    });
  });
}

test('a pointer that goes down again without having lifted keeps its first stroke and writes the second', async ({
  page,
}) => {
  await open(page);
  await press(page, line(300, 300, 500, 300));
  await press(page, line(300, 360, 500, 360));
  expect(await state(page)).toEqual({ events: ['down', 'up', 'down'], ops: ['add 1'], strokes: 1 });
  await page.evaluate((id) => {
    document.getElementById('host')?.dispatchEvent(
      new PointerEvent('pointerup', {
        pointerId: id,
        pointerType: 'pen',
        clientX: 500,
        clientY: 360,
        bubbles: true,
      }),
    );
  }, STUCK);
  await settle(page);
  expect(await state(page)).toEqual({
    events: ['down', 'up', 'down', 'up'],
    ops: ['add 1', 'add 1'],
    strokes: 2,
  });
});

test('a contact that goes on after the window lost the focus writes on in a new stroke', async ({
  page,
}) => {
  await open(page);
  await press(page, line(300, 300, 400, 300));
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });

  // The pen was on the page all along: the rest of the word is not left out.
  await page.evaluate(async (id) => {
    const host = document.getElementById('host') as HTMLElement;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    const event = (name: string, x: number, buttons: number) =>
      new PointerEvent(name, {
        pointerId: id,
        pointerType: 'pen',
        clientX: x,
        clientY: 300,
        pressure: buttons ? 0.5 : 0,
        buttons,
        button: name === 'pointermove' ? -1 : 0,
        bubbles: true,
        cancelable: true,
      });
    for (let x = 410; x <= 500; x += 10) {
      host.dispatchEvent(event('pointermove', x, 1));
      await frame();
    }
    host.dispatchEvent(event('pointerup', 500, 0));
  }, STUCK);
  await settle(page);
  const after = await state(page);
  expect(after).toEqual({
    events: ['down', 'up', 'down', 'up'],
    ops: ['add 1', 'add 1'],
    strokes: 2,
  });
  // The second stroke holds the samples that came after the pause, not just a dot.
  const widths = await page.evaluate(() => {
    const bench = window.bench;
    if (!bench) return [];
    const bounds = bench.engine.inkBounds(bench.pages[0] ?? '');
    return bounds ? [bounds.w] : [];
  });
  expect(widths[0]).toBeGreaterThan(120);
});

// ----- the Linux pen helper beside WebKit's emulated mouse (13 December 2026) -----
//
// `?source=gtk`: the test plays the helper. Its source kept a contact open until the helper's
// `up` or `cancel`; when that never came, every later pen down was dropped as the old
// contact's emulated mouse and the pen wrote nothing for the rest of the session. Now the lift
// of the emulated mouse decides: a helper that still shows the contact then and stays silent
// while the mouse stays up is switched off, and the mouse's part of the stroke is drawn
// (src/input/sim has the orders).

type Point = [number, number];

/** The pen's emulated mouse, as WebKitGTK sends it: pointer 1, on the canvas. */
async function mouse(page: Page, name: string, at: Point, buttons: number): Promise<void> {
  await page.evaluate(
    ([type, [x, y], held]) => {
      document.getElementById('host')?.dispatchEvent(
        new PointerEvent(type, {
          pointerId: 1,
          pointerType: 'mouse',
          clientX: x,
          clientY: y,
          buttons: held,
          button: type === 'pointermove' ? -1 : 0,
          bubbles: true,
          cancelable: true,
        }),
      );
    },
    [name, at, buttons] as const,
  );
}

/**
 * A pen contact along `points`, one sample per frame: from the helper, from the emulated mouse,
 * or from both as in the app. It does not lift unless `lift` says who reports the lift.
 */
async function contact(
  page: Page,
  points: Point[],
  from: { helper?: boolean; mouse?: boolean; lift?: ('helper' | 'mouse')[] },
): Promise<void> {
  await page.evaluate(
    async ([list, who]) => {
      const helper = window.bench?.helper;
      const host = document.getElementById('host') as HTMLElement;
      const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
      const dom = (name: string, [x, y]: [number, number], buttons: number) =>
        host.dispatchEvent(
          new PointerEvent(name, {
            pointerId: 1,
            pointerType: 'mouse',
            clientX: x,
            clientY: y,
            buttons,
            button: name === 'pointermove' ? -1 : 0,
            bubbles: true,
            cancelable: true,
          }),
        );
      const first = list[0] as [number, number];
      const last = list[list.length - 1] as [number, number];
      if (who.helper) helper?.send(1, ...first);
      if (who.mouse) dom('pointerdown', first, 1);
      for (const p of list.slice(1)) {
        await frame();
        if (who.helper) helper?.send(2, ...p);
        if (who.mouse) dom('pointermove', p, 1);
      }
      await frame();
      if (who.lift?.includes('helper')) helper?.send(3, ...last);
      if (who.lift?.includes('mouse')) dom('pointerup', last, 0);
      await frame();
    },
    [points, from] as const,
  );
}

/**
 * The pen writes on along y and lifts, and only its emulated mouse says so: a move every frame,
 * 10 px each, from x0 to x1. With `blur` the window loses the focus first.
 */
async function mouseWritesOn(
  page: Page,
  x0: number,
  x1: number,
  y: number,
  blur = false,
): Promise<void> {
  await page.evaluate(
    async ([from, to, at, away]) => {
      const host = document.getElementById('host') as HTMLElement;
      const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
      const dom = (name: string, x: number, buttons: number) =>
        host.dispatchEvent(
          new PointerEvent(name, {
            pointerId: 1,
            pointerType: 'mouse',
            clientX: x,
            clientY: at,
            buttons,
            button: name === 'pointermove' ? -1 : 0,
            bubbles: true,
            cancelable: true,
          }),
        );
      if (away) window.dispatchEvent(new Event('blur'));
      for (let x = from; x <= to; x += 10) {
        await frame();
        dom('pointermove', x, 1);
      }
      dom('pointerup', to, 0);
      await frame();
    },
    [x0, x1, y, blur] as const,
  );
}

const helperState = (page: Page) =>
  page.evaluate(() => {
    const helper = window.bench?.helper;
    if (!helper) throw new Error('no helper');
    const { subscribed, degraded } = helper.state();
    return { subscribed, missed: degraded, gaveUp: helper.degraded };
  });

const inkWidth = (page: Page) =>
  page.evaluate(() => {
    const bench = window.bench;
    return bench?.engine.inkBounds(bench.pages[0] ?? '')?.w ?? 0;
  });

async function openWithHelper(page: Page): Promise<void> {
  await open(page, '?source=gtk');
  expect(await page.evaluate(() => window.bench?.engine.info().source)).toBe('gtk');
  // The pen comes into range: from here its emulated mouse is the helper's to judge.
  await page.evaluate(() => window.bench?.helper?.send(5));
}

for (const blur of [false, true]) {
  test(`a helper that dies in the middle of a stroke${blur ? ' whose window then loses the focus' : ''} is switched off at the lift: the stroke is whole and the pen writes on`, async ({
    page,
  }) => {
    await openWithHelper(page);
    await contact(page, line(300, 300, 360, 300, 6), { helper: true, mouse: true });
    // The helper dies here. The pen writes on for more than half a second and lifts: only its
    // emulated mouse says so.
    await mouseWritesOn(page, 370, 720, 300, blur);
    // The helper has had its time to speak.
    await page.waitForTimeout(350);
    await settle(page);
    // The helper's part is kept, and the rest of the line is there too: 420 px in all, of
    // which the helper drew 60 (200 px are more than 120 page units, see above).
    const drawn = { events: ['down', 'up', 'down', 'up'], ops: ['add 1', 'add 1'], strokes: 2 };
    expect(await state(page)).toEqual(drawn);
    expect(await inkWidth(page)).toBeGreaterThan(250);
    expect(await helperState(page)).toEqual({ subscribed: false, missed: 0, gaveUp: 1 });

    // A helper that was only held up and reports the stroke now draws nothing over it.
    await page.evaluate(() => {
      const helper = window.bench?.helper;
      for (let x = 370; x <= 720; x += 50) helper?.send(2, x, 300);
      helper?.send(3, 720, 300);
    });
    await settle(page);
    expect(await state(page)).toEqual(drawn);

    // The next contact is drawn from the DOM, at once.
    await contact(page, line(300, 360, 500, 360), { mouse: true, lift: ['mouse'] });
    await settle(page);
    expect((await state(page)).strokes).toBe(3);
  });
}

test('a helper that is held up over the lift and reports in time draws its stroke once and stays on', async ({
  page,
}) => {
  await openWithHelper(page);
  await contact(page, line(300, 300, 360, 300, 6), { helper: true, mouse: true });
  // The helper's Channel is held up while the mouse's events arrive. Its backlog comes right
  // after the mouse's lift.
  await page.evaluate(async () => {
    const helper = window.bench?.helper;
    const host = document.getElementById('host') as HTMLElement;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    const dom = (name: string, x: number, buttons: number) =>
      host.dispatchEvent(
        new PointerEvent(name, {
          pointerId: 1,
          pointerType: 'mouse',
          clientX: x,
          clientY: 300,
          buttons,
          button: name === 'pointermove' ? -1 : 0,
          bubbles: true,
          cancelable: true,
        }),
      );
    const sampled: number[] = [];
    for (let x = 370; x <= 720; x += 10) {
      await frame();
      sampled.push(performance.now());
      dom('pointermove', x, 1);
    }
    dom('pointerup', 720, 0);
    sampled.forEach((at, i) => helper?.send(2, 370 + i * 10, 300, at));
    helper?.send(3, 720, 300);
  });
  await page.waitForTimeout(350);
  await settle(page);
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });
  expect(await inkWidth(page)).toBeGreaterThan(250);
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 0, gaveUp: 0 });
});

test('a mouse that presses twice just before the pen rests does not switch a healthy helper off', async ({
  page,
}) => {
  await openWithHelper(page);
  await contact(page, line(300, 300, 400, 300, 6), { helper: true, mouse: true });
  // The mouse lifts and presses again where the pen was a moment ago, and then the pen holds
  // still inside the stroke: the helper has nothing to say for longer than it is given after
  // a lift.
  await mouse(page, 'pointerup', [380, 300], 0);
  await mouse(page, 'pointerdown', [380, 300], 1);
  await page.waitForTimeout(400);
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 0, gaveUp: 0 });
  // The pen writes on and lifts.
  await page.evaluate(async () => {
    const helper = window.bench?.helper;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    for (let x = 410; x <= 700; x += 10) {
      await frame();
      helper?.send(2, x, 300);
    }
    helper?.send(3, 700, 300);
  });
  await mouse(page, 'pointerup', [700, 300], 0);
  await page.waitForTimeout(350);
  await settle(page);
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });
  expect(await inkWidth(page)).toBeGreaterThan(300);
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 0, gaveUp: 0 });
});

test('a helper whose lift is lost when the window loses the focus does not stop the pen from writing', async ({
  page,
}) => {
  await openWithHelper(page);
  await contact(page, line(300, 300, 500, 300), { helper: true, mouse: true });
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });

  // Neither the helper nor the mouse ever reports the lift. The pen comes down again, and the
  // helper says nothing of it: at this lift it is found gone.
  await contact(page, line(300, 360, 500, 360), { mouse: true, lift: ['mouse'] });
  await page.waitForTimeout(350);
  await settle(page);
  expect(await state(page)).toEqual({
    events: ['down', 'up', 'down', 'up'],
    ops: ['add 1', 'add 1'],
    strokes: 2,
  });
  expect(await helperState(page)).toEqual({ subscribed: false, missed: 0, gaveUp: 1 });
});

test('a contact the helper missed and reports after the mouse drew it is one stroke', async ({
  page,
}) => {
  await openWithHelper(page);
  // The helper is held up: the watchdog gives the contact to the mouse.
  const began = await page.evaluate(() => performance.now());
  await contact(page, line(300, 300, 500, 300), { mouse: true, lift: ['mouse'] });
  await settle(page);
  const drawn = { events: ['down', 'up'], ops: ['add 1'], strokes: 1 };
  expect(await state(page)).toEqual(drawn);

  // Its report arrives when the pen is up again: sampled when the contact was made.
  await page.evaluate(async (at) => {
    const helper = window.bench?.helper;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    helper?.send(1, 300, 300, at);
    for (let i = 1; i <= 10; i++) helper?.send(2, 300 + i * 20, 300, at + i * 16);
    await frame();
    helper?.send(3, 500, 300, at + 170);
    await frame();
  }, began);
  await settle(page);
  expect(await state(page)).toEqual(drawn);
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 1, gaveUp: 0 });

  // A contact the helper reports in time is its own.
  await contact(page, line(300, 360, 500, 360), {
    helper: true,
    mouse: true,
    lift: ['helper', 'mouse'],
  });
  await settle(page);
  expect((await state(page)).strokes).toBe(2);
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 1, gaveUp: 0 });
});

test('a helper contact that is alive after the window lost the focus writes on in a new stroke', async ({
  page,
}) => {
  await openWithHelper(page);
  await contact(page, line(300, 300, 400, 300), { helper: true, mouse: true });
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });

  // The pen was on the page all along: the rest of the word is not left out.
  await page.evaluate(async () => {
    const helper = window.bench?.helper;
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    for (let x = 410; x <= 500; x += 10) {
      await frame();
      helper?.send(2, x, 300);
    }
    helper?.send(3, 500, 300);
  });
  await mouse(page, 'pointerup', [500, 300], 0);
  await settle(page);
  expect(await state(page)).toEqual({
    events: ['down', 'up', 'down', 'up'],
    ops: ['add 1', 'add 1'],
    strokes: 2,
  });
  expect(await inkWidth(page)).toBeGreaterThan(120);
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 0, gaveUp: 0 });
});

test('a helper lift that arrives after the window lost the focus makes no dot', async ({
  page,
}) => {
  await openWithHelper(page);
  await contact(page, line(300, 300, 400, 300), { helper: true, mouse: true });
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await page.waitForTimeout(100);
  await page.evaluate(() => window.bench?.helper?.send(3, 400, 300));
  await mouse(page, 'pointerup', [400, 300], 0);
  await settle(page);
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 0, gaveUp: 0 });

  // The next contact is an ordinary helper contact.
  await contact(page, line(300, 360, 500, 360), {
    helper: true,
    mouse: true,
    lift: ['helper', 'mouse'],
  });
  await settle(page);
  expect((await state(page)).strokes).toBe(2);
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 0, gaveUp: 0 });
});

test('a pen tap the helper reports on a popover over the page is no stroke', async ({ page }) => {
  await openWithHelper(page);
  // A popover over the page, as the pen popover of the editor: the emulated mouse presses
  // it, not the canvas, but the helper reports the pen wherever it is in the window.
  await page.evaluate(() => {
    const popover = document.createElement('div');
    popover.id = 'popover';
    popover.style.cssText =
      'position:fixed;left:250px;top:250px;width:300px;height:100px;z-index:5';
    document.body.appendChild(popover);
  });
  await contact(page, line(300, 300, 310, 300, 3), { helper: true, lift: ['helper'] });
  await settle(page);
  expect(await state(page)).toEqual({ events: [], ops: [], strokes: 0 });

  // Beside the popover the pen writes.
  await contact(page, line(300, 400, 500, 400), {
    helper: true,
    mouse: true,
    lift: ['helper', 'mouse'],
  });
  await settle(page);
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });
  expect(await helperState(page)).toEqual({ subscribed: true, missed: 0, gaveUp: 0 });
});

test('a listener that throws at pen down loses no stroke and leaves the pen up', async ({
  page,
}) => {
  await open(page);
  await page.evaluate(() => {
    let thrown = false;
    window.bench?.engine.on('pen', ({ down }) => {
      if (!down || thrown) return;
      thrown = true;
      throw new Error('a listener of the editor failed');
    });
  });
  await stroke(page, line(300, 300, 500, 300));
  await settle(page);
  expect(await state(page)).toEqual({ events: ['down', 'up'], ops: ['add 1'], strokes: 1 });

  // The pen is up for the engine: the page scrolls, which it never does under the pen.
  const scrolled = await page.evaluate(() => {
    const engine = window.bench?.engine;
    const before = engine?.viewport().column.y ?? 0;
    document
      .getElementById('host')
      ?.dispatchEvent(new WheelEvent('wheel', { deltaY: 200, bubbles: true, cancelable: true }));
    return (engine?.viewport().column.y ?? 0) - before;
  });
  expect(scrolled).toBeGreaterThan(0);
});

/**
 * One pen contact along `points` (CSS px of the WebView) as the Linux helper reports it: wire
 * messages of version 1 (crates/plugin-pen-gtk/src/map.rs), one per animation frame.
 */
async function helperStroke(page: Page, points: [number, number][]): Promise<void> {
  await page.evaluate(async (list) => {
    const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    const send = (phase: number, [x, y]: [number, number]) => {
      const t = performance.now();
      window.bench?.helper?.message([
        1,
        phase,
        0,
        2,
        1,
        t,
        t,
        1,
        x,
        y,
        phase === 3 ? 0 : 30000,
        0,
        0,
        0,
      ]);
    };
    const last = list[list.length - 1] as [number, number];
    send(0, list[0] as [number, number]);
    send(1, list[0] as [number, number]);
    for (const p of list.slice(1)) {
      await frame();
      send(2, p);
    }
    send(3, last);
    await frame();
  }, points);
}

test('a pen the Linux helper reports on a bar above the page draws nothing and erases nothing', async ({
  page,
}) => {
  const ops = () => page.evaluate(() => (window.bench?.ops ?? []).map((op) => op.type));
  const tap = (x: number, y: number) =>
    helperStroke(page, [
      [x, y],
      [x, y],
    ]);
  await open(page, '?source=gtk&bar=1');
  // The person wrote two lines below the bar and scrolled on: the first one now lies under
  // the bar, 20 px below the top of the window.
  await helperStroke(page, line(500, 100, 700, 100));
  await helperStroke(page, line(500, 300, 700, 300));
  await settle(page);
  expect(await ops()).toEqual(['add', 'add']);
  await page.evaluate(() => {
    document
      .getElementById('host')
      ?.dispatchEvent(new WheelEvent('wheel', { deltaY: 80, bubbles: true, cancelable: true }));
  });
  await settle(page);

  // A pen tap on a button of the bar is no contact on the page: no dot under the bar.
  await tap(600, 20);
  await settle(page);
  expect(await ops()).toEqual(['add', 'add']);
  expect((await counts(page))[0]).toBe(2);

  // With the eraser chosen the same tap erases nothing of the line it cannot see, and the
  // engine reports no pen contact (the editor closes an open menu at the next pen-up).
  await page.evaluate(() => window.bench?.engine.setTool({ kind: 'eraser' }));
  await tap(600, 20);
  await settle(page);
  expect(await ops()).toEqual(['add', 'add']);
  expect((await counts(page))[0]).toBe(2);
  expect(await page.evaluate(() => window.bench?.events)).toEqual(['down', 'up', 'down', 'up']);

  // Below the bar the helper's pen works as before: the eraser takes the second line.
  await tap(600, 220);
  await settle(page);
  expect(await ops()).toEqual(['add', 'add', 'erase']);
  expect((await counts(page))[0]).toBe(1);
});

// #24: on R1 (WebKitGTK painting on the CPU, compositing on the GPU) a 1 px seam showed the
// paper at every tile edge at any zoom where the stage scaled its tiles: their edges fell
// between device pixels. Once a zoom has settled the stage only translates, and every tile sits
// on whole device pixels, 512 of them wide, against its neighbours, at any pixel ratio.
for (const dpr of [1, 1.25, 1.5, 2, 3]) {
  test(`settled tiles sit 1:1 on whole device pixels at pixel ratio ${dpr}`, async ({
    browser,
  }) => {
    const context = await browser.newContext({
      viewport: { width: 1280, height: 800 },
      deviceScaleFactor: dpr,
    });
    const page = await context.newPage();
    try {
      await open(page);
      for (const factor of [1.25, 1.25, 1.31, 0.7]) {
        await page.evaluate(
          (f) =>
            window.bench?.engine.setZoom((window.bench?.engine.viewport().zoom ?? 1) * f, 413, 297),
          factor,
        );
        // The tiles for the new zoom come 150 ms after the view is quiet; the old ones go once
        // the new ones cover the screen.
        const seen = () =>
          page.evaluate(() => {
            const host = document.getElementById('host') as HTMLElement;
            const stage = [...host.children].find(
              (c): c is HTMLElement => c instanceof HTMLElement && c.style.transform !== '',
            );
            const ratio = devicePixelRatio;
            // What waits beside the screen, and the coarse picture behind a complete screen, take
            // no part in the frame.
            const shown = [...(stage?.querySelectorAll('canvas') ?? [])].filter((c) =>
              c.checkVisibility({ visibilityProperty: true }),
            );
            const tiles = shown.map((c) => {
              const r = c.getBoundingClientRect();
              const edges = [r.left, r.top, r.right, r.bottom].map((v) => v * ratio);
              // Layout keeps lengths in 1/64 CSS px, so an edge can miss the device pixel by a
              // few hundredths; the painter snaps it. Far from half a pixel, every edge snaps to
              // the same pixel as its neighbour's.
              const off = Math.max(...edges.map((v) => Math.abs(v - Math.round(v))));
              const [left = 0, top = 0, right = 0, bottom = 0] = edges.map(Math.round);
              return { off: off < 0.1, w: right - left, h: bottom - top };
            });
            return {
              transform: stage?.style.transform ?? '',
              tiles: tiles.length,
              // Each tile snapped to 512 device px: shown 1:1, without a seam.
              bad: tiles.filter((t) => !t.off || t.w !== 512 || t.h !== 512),
            };
          });
        await expect
          .poll(seen, { timeout: 5_000 })
          .toMatchObject({ transform: expect.not.stringContaining('scale'), bad: [] });
        expect((await seen()).tiles).toBeGreaterThan(0);
      }
    } finally {
      await context.close();
    }
  });
}
