// Kurs, round of 23 December 2026 (docs/screens/course.md, "Weiterschreiben" and page.loading):
// the main action says what it does. While the newest lecture is from today it goes on with that
// lecture; a second press of Mitschreiben used to start an empty one. The header is there from the
// start and nothing moves when the course arrives. Each test failed before its change.

import { expect, test, type Page } from '@playwright/test';
import { dash, editorReady, pagesOf, path } from './editor-probe';

test.use({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 1280, height: 800 } });

const FIRST = 'Theoretische Informatik';
const start = (page: Page) => page.locator('[data-action="lecture.start"]');
const goOn = (page: Page) => page.locator('[data-action="lecture.continue"]');
const newest = (page: Page) => page.locator('.newest .caption .title');

/** The demo as it is at `at`; the demo's own dates hold in the week from 13 December 2026. */
async function openCourseAt(page: Page, at: string) {
  await page.clock.setFixedTime(new Date(at));
  await page.goto('/?mock=demo');
  await page.getByRole('link', { name: new RegExp(`^${FIRST}`) }).click();
  await expect(newest(page)).toHaveText('Vorlesung 8');
}

test.describe('the main action', () => {
  test('starts the next lecture, then goes on with it on its last page', async ({
    page,
    browserName,
  }) => {
    await openCourseAt(page, '2026-12-14T10:15:00+01:00');
    await expect(start(page)).toHaveText('Mitschreiben');
    await expect(goOn(page)).toHaveCount(0);
    await start(page).click();
    await editorReady(page);
    await expect(page.locator('h1#editor-title')).toHaveText('Vorlesung 9');
    if (browserName === 'chromium') {
      const cdp = await page.context().newCDPSession(page);
      const stage = await page.locator('.stage').boundingBox();
      if (!stage) throw new Error('no stage');
      await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 200));
      await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
    }
    await page.locator('[data-action="nav.back"]').click();

    // The same day: no tenth lecture, the ninth again.
    await expect(goOn(page)).toHaveText('Weiterschreiben');
    await expect(start(page)).toHaveCount(0);
    await goOn(page).click();
    await editorReady(page);
    await expect(page.locator('h1#editor-title')).toHaveText('Vorlesung 9');
    const pages = await pagesOf(page);
    await expect(page).toHaveURL(new RegExp(`/page/${pages.at(-1)?.id}$`));
    await page.locator('[data-action="nav.back"]').click();
    await expect(newest(page)).toHaveText('Vorlesung 9');
    // N does the same.
    await page.keyboard.press('n');
    await editorReady(page);
    await expect(page.locator('h1#editor-title')).toHaveText('Vorlesung 9');
  });

  test('a second lecture on the same day is in ⋮, on other days it is not', async ({ page }) => {
    await openCourseAt(page, '2026-12-14T10:15:00+01:00');
    const more = page.locator('[data-action="more.open"]');
    await more.click();
    await expect(page.getByRole('menuitem', { name: 'Umbenennen' })).toBeVisible();
    await expect(page.getByRole('menuitem', { name: 'Neue Vorlesung' })).toHaveCount(0);
    await page.keyboard.press('Escape');
    await start(page).click();
    await editorReady(page);
    await page.locator('[data-action="nav.back"]').click();
    await expect(goOn(page)).toBeVisible();
    await more.click();
    await page.getByRole('menuitem', { name: 'Neue Vorlesung' }).click();
    await editorReady(page);
    await expect(page.locator('h1#editor-title')).toHaveText('Vorlesung 10');
  });

  test('is Mitschreiben again when the window comes back the next day', async ({ page }) => {
    await openCourseAt(page, '2026-12-14T23:40:00+01:00');
    await start(page).click();
    await editorReady(page);
    await page.locator('[data-action="nav.back"]').click();
    await expect(goOn(page)).toBeVisible();
    await page.clock.setFixedTime(new Date('2026-12-15T08:00:00+01:00'));
    await page.evaluate(() => dispatchEvent(new Event('focus')));
    await expect(start(page)).toBeVisible();
    await expect(goOn(page)).toHaveCount(0);
  });
});

for (const { width, height, touch } of [
  { width: 412, height: 915, touch: true },
  { width: 800, height: 1280, touch: true },
  { width: 1280, height: 800, touch: false },
  { width: 1920, height: 1080, touch: false },
]) {
  test.describe(`while the course loads, ${width} × ${height}`, () => {
    test.use({ viewport: { width, height }, hasTouch: touch });

    /** Where the header's controls, the lines and the sheets stand. */
    const places = (page: Page) =>
      page.evaluate(() => {
        const at = (el: Element | undefined | null) => {
          const r = el?.getBoundingClientRect();
          return r ? [r.left, r.top, r.right, r.bottom].map(Math.round) : null;
        };
        const items = [...document.querySelectorAll('main ul.grid > li')];
        const below = items[1];
        return {
          action: at(document.querySelector('[data-action="lecture.start"]')),
          more: at(document.querySelector('[data-action="more.open"]')),
          count: at(document.querySelector('p.meta'))?.[1],
          caption: at(document.querySelector('.newest .caption')),
          // The first sheet of the newest row and of the first tile, and the lines under them.
          sheet: at(document.querySelector('.newest .sheet')),
          page: at(document.querySelector('.newest .page-label')),
          tile: at(below?.querySelector('.sheet')),
          title: at(below?.querySelector('.title'))?.slice(0, 2),
          meta: at(below?.querySelector('.meta'))?.slice(0, 2),
        };
      });

    test('the header is there and nothing moves when the course arrives', async ({ page }) => {
      await page.goto('/?mock=demo&latency=1200');
      await page.getByRole('link', { name: new RegExp(`^${FIRST}`) }).click({ timeout: 10_000 });
      await expect(page.locator('ul.grid[aria-busy="true"]')).toBeVisible();
      await expect(start(page)).toBeVisible();
      await expect(page.locator('[data-action="more.open"]')).toBeVisible();
      const before = await places(page);
      expect(before.tile).not.toBeNull();
      await expect(newest(page)).toHaveText('Vorlesung 8', { timeout: 10_000 });
      await expect(page.locator('ul.grid[aria-busy="true"]')).toHaveCount(0);
      expect(await places(page)).toEqual(before);
    });
  });
}

test('⋮ and Mitschreiben pressed while the course loads act when it is there', async ({ page }) => {
  await page.goto('/?mock=demo&latency=1200');
  const course = page.getByRole('link', { name: new RegExp(`^${FIRST}`) });
  await course.click({ timeout: 10_000 });
  await expect(page.locator('ul.grid[aria-busy="true"]')).toBeVisible();
  await page.locator('[data-action="more.open"]').click();
  await expect(page.getByRole('menuitem', { name: 'Umbenennen' })).toBeVisible({ timeout: 10_000 });
  await page.keyboard.press('Escape');
  await page.locator('[data-action="nav.back"]').click();
  await course.click({ timeout: 10_000 });
  await expect(page.locator('ul.grid[aria-busy="true"]')).toBeVisible();
  await start(page).click();
  await editorReady(page);
  await expect(page.locator('h1#editor-title')).toHaveText('Vorlesung 9');
});

test('a refused name is read out: its line is a live region before it comes', async ({ page }) => {
  await page.goto('/?mock=demo');
  await page.getByRole('link', { name: new RegExp(`^${FIRST}`) }).click();
  await expect(newest(page)).toHaveText('Vorlesung 8');
  await page.locator('[data-action="more.open"]').click();
  await page.getByRole('menuitem', { name: 'Umbenennen' }).click();
  const field = page.getByRole('textbox', { name: 'Name des Kurses' });
  await field.fill('');
  const live = page.locator('main [aria-live="polite"]');
  await expect(live).toHaveCount(1);
  await page.keyboard.press('Enter');
  await expect(live).toHaveText('Gib dem Kurs einen Namen.');
});
