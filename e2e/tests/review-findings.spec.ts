// The editor against the MockBackend, for two findings of the Test 1 review (13 December 2026):
// a stroke written while the lecture is still loading is saved, and a selection dragged onto
// the empty page after the last one ends up there in the core as on the screen.

import { expect, test, type CDPSession, type Page } from '@playwright/test';

type Mock = {
  call: (name: string, args: object) => Promise<unknown>;
};
const mockOf = 'paigaresMock';

/** Strokes per page of the lecture in the editor's URL, read from the mock. */
async function strokesPerPage(page: Page): Promise<number[]> {
  const match = /\/course\/([0-9A-Z]{26})\/(?:lecture|section)\/([0-9A-Z]{26})/.exec(
    new URL(page.url()).hash,
  );
  return page.evaluate(
    async ([name, course, section]) => {
      const mock = (globalThis as unknown as Record<string, Mock>)[name as string] as Mock;
      const lib = (await mock.call('library.list', {})) as {
        courses: { id: string }[];
      };
      const courseId = course ?? lib.courses[0]?.id;
      const got = (await mock.call('course.get', { course: courseId })) as {
        sections: { id: string }[];
      };
      const sectionId = section ?? got.sections[0]?.id;
      const list = (await mock.call('page.list', { course: courseId, section: sectionId })) as {
        pages: { strokes: number }[];
      };
      return list.pages.map((p) => p.strokes);
    },
    [mockOf, match?.[1], match?.[2]],
  );
}

async function editorReady(page: Page) {
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
}

function pen(cdp: CDPSession) {
  return (type: 'mousePressed' | 'mouseMoved' | 'mouseReleased', x: number, y: number) =>
    cdp.send('Input.dispatchMouseEvent', {
      type,
      x,
      y,
      pointerType: 'pen',
      button: 'left',
      buttons: type === 'mouseReleased' ? 0 : 1,
      clickCount: 1,
      force: 0.5,
    });
}

async function path(cdp: CDPSession, points: [number, number][]) {
  const send = pen(cdp);
  const [first, ...rest] = points;
  if (!first) return;
  await send('mousePressed', first[0], first[1]);
  for (const [x, y] of rest) await send('mouseMoved', x, y);
  const last = rest.at(-1) ?? first;
  await send('mouseReleased', last[0], last[1]);
}

const dash = (x: number, y: number): [number, number][] => [
  [x, y],
  [x + 30, y + 4],
  [x + 60, y - 3],
  [x + 90, y + 2],
];

async function newCourse(page: Page) {
  await page.goto('/');
  await page.getByRole('button', { name: 'Kurs anlegen' }).click();
  await page.getByLabel('Name des Kurses').fill('Analysis');
  await page.getByLabel('Name des Kurses').press('Enter');
  await editorReady(page);
}

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 1000 } });

test('a stroke written while the other pages of the lecture still load is saved', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const stage = await page.locator('.stage').boundingBox();
  if (!stage) throw new Error('no stage');
  const x = stage.x + stage.width * 0.3;

  // Three pages: a stroke on page 1, then one on each empty page that follows.
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => strokesPerPage(page)).toEqual([1]);
  for (const pages of [2, 3]) {
    await page.mouse.move(x, stage.y + 300);
    await page.mouse.wheel(0, stage.width * 1.45);
    await path(cdp, dash(x, stage.y + 250));
    await expect.poll(() => strokesPerPage(page)).toHaveLength(pages);
  }
  expect(await strokesPerPage(page)).toEqual([1, 1, 1]);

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
    .poll(async () => (await strokesPerPage(page)).reduce((a, b) => a + b, 0), { timeout: 8000 })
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
  const stage = await page.locator('.stage').boundingBox();
  if (!stage) throw new Error('no stage');
  const x = stage.x + stage.width * 0.3;

  // The foot of page 1 at the top of the screen, the empty page 2 below it.
  await page.mouse.move(x, stage.y + 300);
  await page.mouse.wheel(0, stage.width);
  await path(cdp, dash(x, stage.y + 250));
  await expect.poll(() => strokesPerPage(page)).toEqual([1]);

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

  await expect.poll(() => strokesPerPage(page)).toEqual([0, 1]);
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(errors).toEqual([]);
});
