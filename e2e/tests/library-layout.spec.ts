// Bibliothek layout from the fresh beauty round of 13 December 2026 (docs/screens/library.md):
// one create layout for the first start and the list, one 16 px inset for rows, messages and
// the form.

import { expect, test, type Page } from '@playwright/test';

async function openCreateFromMenu(page: Page) {
  await page.goto('/?mock=demo');
  await page.locator('[data-action="more.open"]').click();
  await page.getByRole('menu').locator('[data-action="course.create"]').click();
  await expect(page.getByLabel('Name des Kurses')).toBeFocused();
}

async function openCreateAtFirstStart(page: Page) {
  await page.goto('/?mock=empty');
  await page.getByRole('button', { name: 'Kurs anlegen' }).click();
  await expect(page.getByLabel('Name des Kurses')).toBeFocused();
}

async function boxes(page: Page) {
  const field = await page.getByLabel('Name des Kurses').boundingBox();
  const submit = await page
    .locator('form.create')
    .getByRole('button', { name: 'Kurs anlegen' })
    .boundingBox();
  return { field, submit };
}

const sizes = [
  { width: 412, height: 915, hasTouch: true },
  { width: 800, height: 1280, hasTouch: true },
  { width: 1280, height: 800, hasTouch: false },
] as const;

for (const size of sizes) {
  test.describe(`Bibliothek at ${size.width} × ${size.height}`, () => {
    test.use({
      viewport: { width: size.width, height: size.height },
      hasTouch: size.hasTouch,
      locale: 'de-DE',
    });

    test('the create form has one layout at the first start and from ⋮', async ({ page }) => {
      await openCreateAtFirstStart(page);
      const first = await boxes(page);
      // The first start's leftover heading is gone: the field is the form's first line.
      await expect(page.getByRole('heading', { name: 'Noch keine Kurse' })).toHaveCount(0);

      await openCreateFromMenu(page);
      const fromMenu = await boxes(page);

      expect(first.field?.x).toBeCloseTo(fromMenu.field?.x ?? -1, 0);
      expect(first.field?.width).toBeCloseTo(fromMenu.field?.width ?? -1, 0);
      expect(first.submit?.x).toBeCloseTo(fromMenu.submit?.x ?? -1, 0);
      // Fresh round, loop 2: one top offset for the form on both paths, on every size.
      expect(first.field?.y).toBeCloseTo(fromMenu.field?.y ?? -1, 0);
      // On the phone Kurs anlegen sits at the foot in both, in the same place.
      if (size.width < 600) {
        expect(first.submit?.y).toBeCloseTo(fromMenu.submit?.y ?? -1, 0);
        expect(first.submit?.y ?? 0).toBeGreaterThanOrEqual(size.height * 0.6);
      }
    });

    test('rows, messages and the form share one text inset', async ({ page }) => {
      await page.goto('/?mock=demo');
      const row = await page.locator('.screen-row .name').first().boundingBox();

      await page.goto('/?mock=empty');
      const empty = await page.getByRole('heading', { name: 'Noch keine Kurse' }).boundingBox();

      await page.goto('/?mock=fail');
      const error = await page.getByRole('heading', { level: 2 }).boundingBox();

      await openCreateAtFirstStart(page);
      const label = await page.getByText('Name des Kurses', { exact: true }).boundingBox();

      expect(label?.x).toBeCloseTo(row?.x ?? -1, 0);
      if (size.width < 600) {
        // On the phone the empty and error messages stand on the page without a card, so they
        // line up with the title, the page's text edge (fresh round, loop 2).
        const title = await page.getByRole('heading', { level: 1 }).boundingBox();
        expect(empty?.x).toBeCloseTo(title?.x ?? -1, 0);
        expect(error?.x).toBeCloseTo(title?.x ?? -1, 0);
      } else {
        expect(empty?.x).toBeCloseTo(row?.x ?? -1, 0);
        expect(error?.x).toBeCloseTo(row?.x ?? -1, 0);
      }
    });
  });
}

// Fresh round, loop 1: the skeleton and the list share one frame and one count-line place on
// every size, so nothing moves when the courses arrive (spec, table.loading). On the phone the
// list starts under the title like every other state, newest first, so the newest course is
// visible without scrolling and the top of the screen is never an empty band.
for (const size of sizes) {
  test.describe(`Bibliothek loading at ${size.width} × ${size.height}`, () => {
    test.use({
      viewport: { width: size.width, height: size.height },
      hasTouch: size.hasTouch,
      locale: 'de-DE',
    });

    test('nothing moves when the courses arrive', async ({ page }) => {
      await page.goto('/?mock=demo&latency=1500');
      const skeleton = page.locator('.screen-frame[aria-busy="true"] .screen-skeleton');
      await expect(skeleton.first()).toBeVisible({ timeout: 1000 });
      const loadingCount = await page.locator('.screen-count').boundingBox();
      const loadingFrame = await page.locator('.screen-frame.list').boundingBox();
      const skeletonRows = await page.locator('.screen-frame.list li').evaluateAll((rows) =>
        rows.map((row) => {
          const box = row.getBoundingClientRect();
          return { y: box.y, height: box.height };
        }),
      );

      const rows = page.locator('.screen-row');
      await expect(rows).toHaveCount(7, { timeout: 10_000 });
      const readyCount = await page.locator('.screen-count').boundingBox();
      const readyFrame = await page.locator('.screen-frame.list').boundingBox();
      const readyRows = await page.locator('.screen-frame.list li').evaluateAll((items) =>
        items.map((item) => {
          const box = item.getBoundingClientRect();
          return { y: box.y, height: box.height };
        }),
      );

      // The count line and the frame's top edge stay where they were.
      expect(readyCount?.y).toBeCloseTo(loadingCount?.y ?? -1, 0);
      expect(readyCount?.height).toBeCloseTo(loadingCount?.height ?? -1, 0);
      expect(readyFrame?.y).toBeCloseTo(loadingFrame?.y ?? -1, 0);
      // Each skeleton row has the place and the height of the row that replaces it (dividers
      // included).
      skeletonRows.forEach((row, i) => {
        expect(readyRows[i]?.y).toBeCloseTo(row.y, 0);
        expect(readyRows[i]?.height).toBeCloseTo(row.height, 0);
      });
    });
  });
}

for (const size of sizes.filter((s) => s.width >= 600)) {
  test.describe(`Bibliothek create from ⋮ at ${size.width} × ${size.height}`, () => {
    test.use({
      viewport: { width: size.width, height: size.height },
      hasTouch: size.hasTouch,
      locale: 'de-DE',
    });

    test('the form sits above the count line, which stays next to its list', async ({ page }) => {
      await openCreateFromMenu(page);
      const form = await page.locator('form.create').boundingBox();
      const count = await page.locator('.screen-count').boundingBox();
      const list = await page.locator('.screen-frame.list').boundingBox();
      expect((form?.y ?? 0) + (form?.height ?? 0)).toBeLessThanOrEqual(count?.y ?? -1);
      // The count line is as close to its list as when the form is closed.
      expect((list?.y ?? 0) - ((count?.y ?? 0) + (count?.height ?? 0))).toBeLessThanOrEqual(8);
    });
  });
}

test.describe('Bibliothek on a phone, 412 × 915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true, locale: 'de-DE' });

  test('the list starts under the title, newest first, like the other states', async ({ page }) => {
    await page.goto('/?mock=demo');
    const rows = page.locator('.screen-row');
    await expect(rows).toHaveCount(7);
    const title = await page.getByRole('heading', { level: 1 }).boundingBox();
    const count = await page.locator('.screen-count').boundingBox();
    const first = await rows.first().boundingBox();
    // No empty band between the title and the count line; the newest course is the first row.
    expect((count?.y ?? 0) - ((title?.y ?? 0) + (title?.height ?? 0))).toBeLessThanOrEqual(40);
    expect(first?.y ?? 0).toBeLessThan(915 * 0.25);
    await expect(rows.first()).toContainText('Theoretische Informatik');

    // The empty state's message surface starts where the count line does.
    await page.goto('/?mock=empty');
    const message = await page.getByRole('heading', { name: 'Noch keine Kurse' }).boundingBox();
    expect(Math.abs((message?.y ?? 0) - (count?.y ?? 0))).toBeLessThanOrEqual(48);
  });

  // Fresh round, loop 2: from ⋮ the existing names stay visible under the field while naming,
  // and Kurs anlegen stays pinned at the foot, where it is at the first start.
  test('creating from ⋮ keeps the list under the field and Kurs anlegen at the foot', async ({
    page,
  }) => {
    await openCreateFromMenu(page);
    const { field, submit } = await boxes(page);
    const count = await page.locator('.screen-count').boundingBox();
    const first = await page.locator('.screen-row').first().boundingBox();
    await expect(page.locator('.screen-row').first()).toBeVisible();
    expect(count?.y ?? 0).toBeGreaterThan((field?.y ?? 0) + (field?.height ?? 0));
    expect(first?.y ?? 0).toBeGreaterThan(count?.y ?? 0);
    expect(first?.y ?? 915).toBeLessThan(915 * 0.6);
    // Pinned: at the foot of the viewport, also after the list scrolls.
    expect(submit?.y ?? 0).toBeGreaterThanOrEqual(915 * 0.75);
    expect((submit?.y ?? 0) + (submit?.height ?? 0)).toBeLessThanOrEqual(915);
    await page.evaluate(() => window.scrollBy(0, 300));
    const scrolled = await page
      .locator('form.create')
      .getByRole('button', { name: 'Kurs anlegen' })
      .boundingBox();
    expect((scrolled?.y ?? 0) + (scrolled?.height ?? 0)).toBeLessThanOrEqual(915);
    expect(scrolled?.y ?? 0).toBeGreaterThanOrEqual(915 * 0.75);
  });

  // Fresh round, loop 2: when the message is the only content, it stands on the page without a
  // card frame.
  test('the empty and error messages have no card frame', async ({ page }) => {
    for (const mock of ['empty', 'fail']) {
      await page.goto(`/?mock=${mock}`);
      const copy = page.locator('.screen-message .copy');
      await expect(copy).toBeVisible();
      const look = await copy.evaluate((el) => {
        const style = getComputedStyle(el);
        return {
          border: style.borderTopWidth,
          background: style.backgroundColor,
          shadow: style.boxShadow,
        };
      });
      expect(look.border).toBe('0px');
      expect(look.background).toBe('rgba(0, 0, 0, 0)');
      expect(look.shadow).toBe('none');
    }
  });
});
