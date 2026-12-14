// The editor against the MockBackend, for the findings of the Test 1 review (13 December 2026)
// that concern the editor's dealings with the core:
// - findings 1 and 6: a stroke written while the lecture still loads is saved, and a selection
//   dragged onto the empty page after the last one ends up there in the core as on the screen;
// - finding 1, the display race: ink that arrives from the core never takes a fresh stroke off
//   the screen;
// - finding 8: while the pen is down the editor neither calls the core nor writes to the DOM;
// - finding 9: the person's own strokes cause no `page.list`.
// Each test from the third on failed before its fix. `editor-probe.ts` holds the pen and the
// probe between the UI and the mock.

import { expect, test, type Page } from '@playwright/test';
import {
  around,
  calls,
  core,
  count,
  dash,
  editorReady,
  hold,
  mockOf,
  mutations,
  newCourse,
  pagesOf,
  path,
  placeOf,
  probe,
  saved,
  shot,
  stillShot,
} from './editor-probe';

type Mock = {
  call: (name: string, args: object) => Promise<unknown>;
  events: (topics: object[], onEvent: (event: unknown) => void) => () => void;
};

async function stageOf(page: Page) {
  const stage = await page.locator('.stage').boundingBox();
  if (!stage) throw new Error('no stage');
  return { ...stage, left: stage.x + stage.width * 0.3 };
}

/** Whether no call reached the core and nothing changed in the DOM while the pen was down. */
async function quietWhileDown(page: Page) {
  return {
    calls: (await calls(page)).filter((c) => c.down).map((c) => c.op),
    mutations: await mutations(page),
  };
}

const QUIET = { calls: [], mutations: [] };

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 1000 } });
// The pen comes through CDP, which only Chromium has.
test.skip(({ browserName }) => browserName !== 'chromium', 'pen input through CDP');

test('a stroke written while the other pages of the lecture still load is saved', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;

  // Three pages: a stroke on page 1, then one on each empty page that follows.
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => saved(page)).toEqual([1]);
  for (const pages of [2, 3]) {
    await page.mouse.move(x, stage.y + 300);
    await page.mouse.wheel(0, stage.width * 1.45);
    await path(cdp, dash(x, stage.y + 250));
    await expect.poll(() => saved(page)).toHaveLength(pages);
  }
  expect(await saved(page)).toEqual([1, 1, 1]);

  // From now on every `ink.page` after the first of an editor takes 400 ms.
  await page.evaluate((name) => {
    const mock = (globalThis as unknown as Record<string, Mock>)[name] as Mock;
    const call = mock.call.bind(mock);
    let loads = 0;
    mock.call = (op, args) =>
      op === 'ink.page' && loads++ > 0
        ? new Promise((resolve) => setTimeout(resolve, 400)).then(() => call(op, args))
        : call(op, args);
  }, mockOf);

  // Leave the editor and open the lecture again.
  const hash = new URL(page.url()).hash;
  await page.evaluate(() => (location.hash = '#/'));
  await expect(page.locator('.stage')).toHaveCount(0);
  await page.evaluate((h) => (location.hash = h), hash);
  await editorReady(page);
  // The page shows and takes the pen, while the other pages are still on their way.
  await path(cdp, dash(x, stage.y + 420));
  await expect
    .poll(async () => (await saved(page)).reduce((a, b) => a + b, 0), { timeout: 8000 })
    .toBe(4);
  expect(errors).toEqual([]);
});

test('a selection dragged onto the empty page after the last one moves there in the core', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;

  // The foot of page 1 at the top of the screen, the empty page 2 below it.
  await page.mouse.move(x, stage.y + 300);
  await page.mouse.wheel(0, stage.width);
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => saved(page)).toEqual([1]);

  await page.locator('[data-action="tool.lasso"]').click();
  await path(cdp, [
    [x - 30, stage.y + 220],
    [x + 130, stage.y + 220],
    [x + 130, stage.y + 280],
    [x - 30, stage.y + 280],
    [x - 30, stage.y + 220],
  ]);
  // Drag the selection down onto the empty page.
  const steps: [number, number][] = Array.from({ length: 12 }, (_, i) => [
    x + 45,
    stage.y + 250 + (i * 550) / 11,
  ]);
  await path(cdp, steps);

  await expect.poll(() => saved(page)).toEqual([0, 1]);
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(errors).toEqual([]);
});

// ----- finding 1, the display race -----

test('a fresh stroke stays on the screen when the ink of its page arrives from the core afterwards', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;
  const [first, second] = [around(x, stage.y + 250), around(x, stage.y + 420)];
  const blank = [await stillShot(page, first), await stillShot(page, second)];

  // The core refuses the first stroke for good, so the editor loads the page again, and that
  // answer is 700 ms on its way: it shows the page before the second stroke.
  await probe(page, { firstAdd: 'refuse', late: { 'ink.page': 700 } });
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => count(page, 'ink.page')).toBe(1);
  await path(cdp, dash(x, stage.y + 420));

  // The second stroke is saved, the refused one is not.
  await expect.poll(() => saved(page)).toEqual([1]);
  // The answer arrived: the refused stroke left the screen.
  await expect
    .poll(async () => (await shot(page, first)).equals(blank[0] as Buffer), { timeout: 8000 })
    .toBe(true);
  // The saved one did not, now or a moment later.
  expect((await shot(page, second)).equals(blank[1] as Buffer)).toBe(false);
  await page.waitForTimeout(400);
  expect((await shot(page, second)).equals(blank[1] as Buffer)).toBe(false);
  expect(await saved(page)).toEqual([1]);
  expect(errors).toEqual([]);
});

test('a stroke written before the ink of its own page arrived stays on the screen and is saved', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;
  const [first, second] = [around(x, stage.y + 250), around(x, stage.y + 420)];
  const blank = await stillShot(page, second);
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => saved(page)).toEqual([1]);
  // Painted from the tiles, as it will be after the lecture opens again.
  await page.waitForTimeout(300);
  const inked = await shot(page, first);

  // Every `ink.page` answer takes 600 ms from now on. Leave and open the lecture again.
  await probe(page, { late: { 'ink.page': 600 } });
  const hash = new URL(page.url()).hash;
  await page.evaluate(() => (location.hash = '#/'));
  await expect(page.locator('.stage')).toHaveCount(0);
  await page.evaluate((h) => (location.hash = h), hash);
  // The page stack is laid out and takes the pen; the ink of page 1 is still on its way.
  await expect.poll(() => count(page, 'ink.page')).toBe(1);
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'true');
  await path(cdp, dash(x, stage.y + 420));

  await editorReady(page);
  await expect.poll(() => saved(page)).toEqual([2]);
  // The loaded stroke shows where it was, and the fresh one is still there.
  await expect
    .poll(async () => (await shot(page, first)).equals(inked), { timeout: 8000 })
    .toBe(true);
  expect((await shot(page, second)).equals(blank)).toBe(false);
  expect(errors).toEqual([]);
});

// ----- finding 8: pen down means no core call and no DOM write -----

test('a save that is tried again waits for the pen to lift', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;

  // The first save fails with an error that allows a retry; the editor tries again after
  // 500 ms. By then the next stroke is being written, and it takes 1.5 s.
  await probe(page, { firstAdd: 'retry' });
  await path(cdp, dash(x, stage.y + 250));
  await hold(page, cdp, x, stage.y + 420, 1500);

  // Both strokes are saved in the end, in the order they were written.
  await expect.poll(() => saved(page), { timeout: 8000 }).toEqual([2]);
  expect(await quietWhileDown(page)).toEqual(QUIET);
  const adds = (await calls(page)).filter((c) => c.op === 'ink.add');
  expect(adds).toHaveLength(3);
  expect(errors).toEqual([]);
});

test('an answer that arrives during the next stroke changes nothing until the pen lifts', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;

  // A stroke and its undo: Wiederholen shows in its slot.
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => saved(page)).toEqual([1]);
  await page.locator('[data-action="edit.undo"]').click();
  await expect.poll(() => saved(page)).toEqual([0]);
  const redo = page.locator('[data-action="edit.redo"]');
  await expect(redo).toBeVisible();

  // The disk is slow: `ink.add` takes 400 ms. The answer for the first stroke (and the events
  // that follow it) arrive while the second is being written.
  await probe(page, { slow: { 'ink.add': 400 } });
  await path(cdp, dash(x, stage.y + 250));
  await hold(page, cdp, x, stage.y + 420, 1400);

  await expect.poll(() => saved(page), { timeout: 8000 }).toEqual([2]);
  // Writing ends the redo: the button goes, but not under the pen.
  await expect(redo).toHaveCount(0);
  expect(await quietWhileDown(page)).toEqual(QUIET);
  expect(errors).toEqual([]);
});

test('what another window changes waits for the pen to lift', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;
  const { course } = placeOf(page);
  const pageId = (await pagesOf(page))[0]?.id ?? '';
  const first = around(x, stage.y + 250);
  const blank = await stillShot(page, first);

  // A second window on the same core. It listens to the page, so it knows the stroke's id.
  const other = await page.evaluate(
    async ([name, id]) => {
      const w = globalThis as unknown as Record<string, unknown>;
      const mock = w[name] as Mock;
      const { session } = (await mock.call('session.open', {})) as { session: string };
      const strokes: string[] = [];
      w['otherWindow'] = strokes;
      mock.events([{ topic: 'page', page: id }], (event) => {
        const e = event as { type: string; delta?: { upserted: string[] } };
        if (e.type === 'ink_changed') strokes.push(...(e.delta?.upserted ?? []));
      });
      return session;
    },
    [mockOf, pageId] as const,
  );
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => saved(page)).toEqual([1]);
  const strokeId = await page.evaluate(
    () => ((globalThis as unknown as Record<string, string[]>)['otherWindow'] ?? [])[0],
  );
  expect(strokeId).toBeTruthy();

  await probe(page);
  // While the pen is down, the other window renames the course and moves the stroke down.
  await hold(page, cdp, x, stage.y + 420, 1200, async () => {
    await core(page, 'course.rename', { session: other, course, title: 'Analysis II' });
    await core(page, 'ink.transform', {
      session: other,
      page: pageId,
      ids: [strokeId],
      matrix: [1, 0, 0, 1, 0, 400],
    });
  });
  await expect.poll(() => saved(page), { timeout: 8000 }).toEqual([2]);
  expect(await quietWhileDown(page)).toEqual(QUIET);
  // After the lift the editor reads the page list once for the other window's two changes,
  // fetches the moved stroke and shows it at its new place.
  await expect.poll(() => count(page, 'ink.strokes')).toBe(1);
  await expect
    .poll(async () => (await shot(page, first)).equals(blank), { timeout: 8000 })
    .toBe(true);
  expect(await count(page, 'page.list')).toBe(1);
  expect(errors).toEqual([]);
});

// ----- finding 9: no page.list for the person's own strokes -----

/** The heights of the pages the engine laid out, in page units, top to bottom. */
function sheetHeights(page: Page): Promise<number[]> {
  return page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>('.stage div')]
      .filter((el) => el.style.width === '1000px' && el.style.height !== '')
      .map((el) => ({ top: parseFloat(el.style.top), height: parseFloat(el.style.height) }))
      .sort((a, b) => a.top - b.top)
      .map((s) => s.height),
  );
}

test('writing on A4 paper reads the page list only when a stroke made a page', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;
  const { course } = placeOf(page);
  await probe(page);

  // Six strokes on page 1: saved one by one, and the page list is never read.
  for (let i = 0; i < 6; i++) {
    await path(cdp, dash(x, stage.y + 150 + i * 40));
    await expect.poll(() => saved(page)).toEqual([i + 1]);
  }
  // The core's events of the last stroke have arrived by now.
  await page.waitForTimeout(200);
  // Each stroke went to the core in the task of its own pen-up (budget row 9 starts there).
  const adds = (await calls(page)).filter((c) => c.op === 'ink.add');
  expect(adds.map((c) => c.atLift)).toEqual([true, true, true, true, true, true]);
  expect(await count(page, 'page.list')).toBe(0);
  expect(await sheetHeights(page)).toHaveLength(2);

  // A stroke on the empty page after the last one makes it real: one read, and a new empty
  // page follows it. More strokes on the new page read nothing.
  await page.mouse.move(x, stage.y + 300);
  await page.mouse.wheel(0, stage.width * 1.45);
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => saved(page)).toEqual([6, 1]);
  await expect.poll(() => sheetHeights(page)).toHaveLength(3);
  await path(cdp, dash(x, stage.y + 300));
  await path(cdp, dash(x, stage.y + 350));
  await expect.poll(() => saved(page)).toEqual([6, 3]);
  await page.waitForTimeout(200);
  expect(await count(page, 'page.list')).toBe(1);

  // Another window still makes the editor read it again.
  const other = (await core<{ session: string }>(page, 'session.open')).session;
  await core(page, 'course.rename', { session: other, course, title: 'Analysis II' });
  await expect.poll(() => count(page, 'page.list')).toBe(2);
  expect(errors).toEqual([]);
});

test('writing on endless paper grows the page without reading the page list', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await stageOf(page);
  const x = stage.left;
  const { course } = placeOf(page);
  await probe(page);

  // The course gets endless paper in another window (the course screen); the editor follows.
  const other = (await core<{ session: string }>(page, 'session.open')).session;
  await core(page, 'course.set_paper', {
    session: other,
    course,
    paper: { format: 'endless', pattern: 'grid' },
  });
  await expect.poll(() => sheetHeights(page)).toHaveLength(1);
  const [height = 0] = await sheetHeights(page);
  const lists = await count(page, 'page.list');
  expect(lists).toBe(1);

  // Writing down the page, past the foot of the first screen.
  await page.mouse.move(x, stage.y + 300);
  await page.mouse.wheel(0, stage.width * 0.8);
  for (let i = 0; i < 5; i++) {
    await path(cdp, dash(x, stage.y + 300 + i * 80));
    await expect.poll(() => saved(page)).toEqual([i + 1]);
  }
  await page.waitForTimeout(200);
  // The page grew with its ink, and nobody asked the core for the page list.
  expect((await sheetHeights(page))[0]).toBeGreaterThan(height);
  expect(await count(page, 'page.list')).toBe(lists);
  expect(errors).toEqual([]);
});
