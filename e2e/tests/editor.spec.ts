// The editor against the MockBackend: what it tells the core when a lecture opens, and the pen
// popover's colour pick. Both tests failed before their fix (rework of 13 December 2026).

import { expect, test } from '@playwright/test';
import {
  calls,
  core,
  dash,
  editorReady,
  mockOf,
  newCourse,
  pagesOf,
  path,
  placeOf,
  probe,
} from './editor-probe';

interface LastPosition {
  position?: { course: string; section: string; page: string; y: number };
}

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

test.describe('with a pen', () => {
  // The pen comes through CDP, which only Chromium has.
  test.skip(({ browserName }) => browserName !== 'chromium', 'pen input through CDP');

  test('opening a lecture records the reading position without showing the page indicator', async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const { course, section } = placeOf(page);
    const first = (await pagesOf(page))[0]?.id;

    // No scroll: the lecture opened, and that alone is a place to come back to (plan, "Start":
    // the app reopens the last page when it was left less than 2 h ago).
    await expect
      .poll(async () => (await core<LastPosition>(page, 'position.last')).position)
      .toMatchObject({ course, section, page: first });
    await expect(page.locator('.indicator')).toHaveCount(0);

    // Writing without scrolling keeps it, and still no indicator.
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 250));
    await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
    await expect(page.locator('.indicator')).toHaveCount(0);

    // A scroll shows the indicator, as before, and it goes again by itself.
    await page.mouse.move(stage.x + stage.width * 0.5, stage.y + 300);
    await page.mouse.wheel(0, 300);
    await expect(page.locator('.indicator')).toHaveText('Vorlesung 1, Seite 1 von 1');
    await expect(page.locator('.indicator')).toHaveCount(0);

    // Opening it again from the course records it again, once per opening.
    await probe(page);
    const hash = new URL(page.url()).hash;
    await page.evaluate(() => (location.hash = '#/'));
    await expect(page.locator('.stage')).toHaveCount(0);
    await page.evaluate((h) => (location.hash = h), hash);
    await editorReady(page);
    await expect
      .poll(async () => (await calls(page)).filter((c) => c.op === 'position.set').length)
      .toBe(1);
    await page.waitForTimeout(700);
    expect((await calls(page)).filter((c) => c.op === 'position.set')).toHaveLength(1);
    await expect(page.locator('.indicator')).toHaveCount(0);
    expect(errors).toEqual([]);
  });
});

test('picking Rot in the pen popover turns the pen red, in the demo too', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  // The first lecture of the demo's first course, by its address.
  await page.goto('/?mock=demo');
  await page.waitForFunction((name) => name in globalThis, mockOf);
  const { courses } = await core<{ courses: { id: string }[] }>(page, 'library.list');
  const course = courses[0]?.id ?? '';
  const { sections } = await core<{ sections: { id: string }[] }>(page, 'course.get', { course });
  await page.evaluate(
    (hash) => (location.hash = hash),
    `#/course/${course}/lecture/${sections[0]?.id ?? ''}`,
  );
  await editorReady(page);

  // The colour of a token, as the browser resolves it.
  const colourOf = (token: string) =>
    page.evaluate((name) => {
      const probe = document.createElement('span');
      probe.style.background = `var(${name})`;
      document.body.append(probe);
      const colour = getComputedStyle(probe).backgroundColor;
      probe.remove();
      return colour;
    }, token);
  const dot = page.locator('[data-action="pen.1"] .dot');
  const dotColour = () => dot.evaluate((el) => getComputedStyle(el).backgroundColor);
  const red = await colourOf('--ink-red');
  expect(await dotColour()).not.toBe(red);

  // Stift 1 is the active pen: pressing it opens its popover (2 steps to a new colour).
  await page.locator('[data-action="pen.1"]').click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('radio', { name: 'Rot' }).check({ force: true });

  await expect.poll(dotColour).toBe(red);
  await expect(dialog.getByRole('radio', { name: 'Rot' })).toBeChecked();
  await expect(page.locator('.toast')).toHaveCount(0);
  const prefs = await core<{ pens: { colour: object }[] }>(page, 'prefs.get');
  expect(prefs.pens[0]?.colour).toEqual({ ink: 'red' });

  // The pen type as well: Bleistift keeps the colour.
  await dialog.getByRole('radio', { name: 'Bleistift' }).check({ force: true });
  await expect
    .poll(async () => (await core<{ pens: { tool: string }[] }>(page, 'prefs.get')).pens[0]?.tool)
    .toBe('pencil');
  await expect(page.locator('.toast')).toHaveCount(0);
  expect(errors).toEqual([]);
});
