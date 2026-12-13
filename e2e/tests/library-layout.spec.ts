// Bibliothek layout from the fresh beauty round of 13 December 2026 (docs/screens/library.md):
// one create layout for the first start and the list, one 16 px inset for rows, messages and
// the form, and the course list in thumb reach on a phone.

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

      expect(empty?.x).toBeCloseTo(row?.x ?? -1, 0);
      expect(error?.x).toBeCloseTo(row?.x ?? -1, 0);
      expect(label?.x).toBeCloseTo(row?.x ?? -1, 0);
    });
  });
}

test.describe('Bibliothek on a phone, 412 × 915 with touch: thumb reach', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true, locale: 'de-DE' });

  test('the course list sits at the foot of the screen', async ({ page }) => {
    await page.goto('/?mock=demo');
    const rows = page.locator('.screen-row');
    await expect(rows).toHaveCount(7);
    const first = await rows.first().boundingBox();
    const last = await rows.last().boundingBox();
    // The title stays at the top; the rows start below 40 % and end at the page's bottom margin.
    expect(first?.y ?? 0).toBeGreaterThanOrEqual(915 * 0.4);
    expect((last?.y ?? 0) + (last?.height ?? 0)).toBeGreaterThanOrEqual(915 - 40);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollHeight - document.documentElement.clientHeight,
    );
    expect(overflow).toBe(0);
  });
});
