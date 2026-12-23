// Bibliothek layout from the beauty rounds of 13 and 23 December 2026 (docs/screens/library.md):
// one create form for the first start and the list with its buttons under the field, messages and
// the form on the page's text edge without a frame, and the count line next to its list.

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
      // The example shows only while there is no course to look at.
      const example = page.getByText('Zum Beispiel Theoretische Informatik');
      await expect(example).toBeVisible();

      await openCreateFromMenu(page);
      const fromMenu = await boxes(page);
      await expect(example).toHaveCount(0);

      expect(first.field?.x).toBeCloseTo(fromMenu.field?.x ?? -1, 0);
      expect(first.field?.width).toBeCloseTo(fromMenu.field?.width ?? -1, 0);
      expect(first.submit?.x).toBeCloseTo(fromMenu.submit?.x ?? -1, 0);
      // Fresh round, loop 2: one top offset for the form on both paths, on every size.
      expect(first.field?.y).toBeCloseTo(fromMenu.field?.y ?? -1, 0);
      // Kurs anlegen and Abbrechen stand directly under the field, at the first start with the
      // example between them (round of 23 December 2026: on the phone they were at the foot). The
      // line between them is the place of an error, so the form keeps its height when one comes.
      const gap = (b: typeof first) =>
        (b.submit?.y ?? 0) - ((b.field?.y ?? 0) + (b.field?.height ?? 0));
      expect(gap(fromMenu)).toBeLessThanOrEqual(40);
      expect(gap(first)).toBeLessThanOrEqual(56);
      const cancel = await page.getByRole('button', { name: 'Abbrechen' }).boundingBox();
      expect(cancel?.y).toBeCloseTo(fromMenu.submit?.y ?? -1, 0);
    });

    test('messages and the form stand on the title’s edge, without a frame', async ({ page }) => {
      const edge = async () =>
        (await page.getByRole('heading', { level: 1 }).boundingBox())?.x ?? -1;
      const unframed = async () => {
        await expect(page.locator('.screen-frame:not(.list)')).toHaveCount(0);
      };
      for (const mock of ['empty', 'fail']) {
        await page.goto(`/?mock=${mock}`);
        const heading = page.getByRole('heading', { level: 2 });
        expect((await heading.boundingBox())?.x).toBeCloseTo(await edge(), 0);
        await expect(page.locator('.screen-frame')).toHaveCount(0);
      }
      await openCreateAtFirstStart(page);
      const label = page.getByText('Name des Kurses', { exact: true });
      expect((await label.boundingBox())?.x).toBeCloseTo(await edge(), 0);
      await unframed();
      await openCreateFromMenu(page);
      expect((await label.boundingBox())?.x).toBeCloseTo(await edge(), 0);
      await unframed();
    });

    // The check on leaving the field would put its error above the buttons and move them away
    // from under the pointer, so the first press did nothing.
    test('Abbrechen under an empty field works with the first press', async ({ page }) => {
      await openCreateFromMenu(page);
      const cancel = page.getByRole('button', { name: 'Abbrechen' });
      if (size.hasTouch) await cancel.tap();
      else await cancel.click();
      await expect(page.getByLabel('Name des Kurses')).toHaveCount(0);
    });
  });
}

// Fresh round, loop 1: the skeleton and the list share one frame on every size, so nothing moves when the courses arrive (spec, table.loading). On the phone the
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
      const loadingFrame = await page.locator('.screen-frame.list').boundingBox();
      const skeletonRows = await page.locator('.screen-frame.list li').evaluateAll((rows) =>
        rows.map((row) => {
          const box = row.getBoundingClientRect();
          return { y: box.y, height: box.height };
        }),
      );

      const rows = page.locator('.screen-row');
      await expect(rows).toHaveCount(7, { timeout: 10_000 });
      const readyFrame = await page.locator('.screen-frame.list').boundingBox();
      const readyRows = await page.locator('.screen-frame.list li').evaluateAll((items) =>
        items.map((item) => {
          const box = item.getBoundingClientRect();
          return { y: box.y, height: box.height };
        }),
      );

      // The count line stands above the list, and the frame's top edge stays where it was.
      const count = await page.getByText('7 Kurse', { exact: true }).boundingBox();
      expect((readyFrame?.y ?? 0) - ((count?.y ?? 0) + (count?.height ?? 0))).toBeCloseTo(8, 0);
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

test.describe('Bibliothek on a phone, 412 × 915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true, locale: 'de-DE' });

  test('the list starts under the title, newest first, like the other states', async ({ page }) => {
    await page.goto('/?mock=demo');
    const rows = page.locator('.screen-row');
    await expect(rows).toHaveCount(7);
    const title = await page.getByRole('heading', { level: 1 }).boundingBox();
    const first = await rows.first().boundingBox();
    const count = await page.getByText('7 Kurse', { exact: true }).boundingBox();
    // No empty band between the title, the count line and the list; the newest course is the
    // first row.
    expect((count?.y ?? 0) - ((title?.y ?? 0) + (title?.height ?? 0))).toBeLessThanOrEqual(40);
    expect((first?.y ?? 0) - ((count?.y ?? 0) + (count?.height ?? 0))).toBeLessThanOrEqual(16);
    await expect(rows.first()).toContainText('Theoretische Informatik');

    // The empty state's message starts where the count line does.
    await page.goto('/?mock=empty');
    const message = await page.getByRole('heading', { name: 'Noch keine Kurse' }).boundingBox();
    expect(Math.abs((message?.y ?? 0) - (count?.y ?? 0))).toBeLessThanOrEqual(48);
  });

  // Fresh round, loop 2: from ⋮ the existing names stay visible under the form while naming.
  test('creating from ⋮ keeps the list under the form', async ({ page }) => {
    await openCreateFromMenu(page);
    const { submit } = await boxes(page);
    const first = await page.locator('.screen-row').first().boundingBox();
    expect(first?.y ?? 0).toBeGreaterThan((submit?.y ?? 0) + (submit?.height ?? 0));
    expect(first?.y ?? 915).toBeLessThan(915 * 0.6);
  });
});
