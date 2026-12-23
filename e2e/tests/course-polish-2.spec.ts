// The Kurs screen after loop 1 of the fresh beauty round (docs/screens/course.md,
// scratchpad loop 1): the phone's name at H2 size and the grid on the screen margin, the stacked
// sheet of the newest row named as a range (replaced in loop 2), the newest lecture's caption as a section header, the
// trash entry in the normal text colour (E1), and a rename that
// keeps its height when the field is empty.

import { expect, test, type Page } from '@playwright/test';

const FIRST = 'Theoretische Informatik';

async function openCourse(page: Page, name = FIRST) {
  await page.goto('/?mock=demo');
  await page.getByRole('link', { name: new RegExp(`^${name}`) }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
}

const list = (page: Page) => page.getByRole('list', { name: 'Vorlesungen' });

const px = (page: Page, selector: string, property: string) =>
  page
    .locator(selector)
    .first()
    .evaluate((el, p) => parseFloat(getComputedStyle(el).getPropertyValue(p)), property);

test.describe('Kurs on a phone, 412 × 915 with touch', () => {
  test.use({ locale: 'de-DE', viewport: { width: 412, height: 915 }, hasTouch: true });

  test('the course name has the H2 size the spec asks for on compact', async ({ page }) => {
    await openCourse(page);
    const h2 = await page.evaluate(() =>
      parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--type-h2-size')),
    );
    expect(await px(page, 'h1', 'font-size')).toBe(h2);
  });

  // The stacked "Seiten 1–2" sheet of loop 1 went in loop 2: the newest row shows single pages
  // at every width (course-polish-3.spec.ts).

  test('the grid starts on the screen margin, the meta line stays on the H1 edge', async ({
    page,
  }) => {
    await openCourse(page);
    // ‹ sits in the page margin with its icon on the margin (base.css), so the icon's left edge
    // is the screen margin.
    const back = await page.locator('[data-action="nav.back"] svg').boundingBox();
    const h1 = await page.getByRole('heading', { level: 1 }).boundingBox();
    const meta = await page.locator('p.meta').boundingBox();
    const first = await list(page).locator('.sheet').first().boundingBox();
    const caption = await list(page).getByText('Vorlesung 8', { exact: true }).boundingBox();
    expect(Math.abs((back?.x ?? 0) - (first?.x ?? 99))).toBeLessThanOrEqual(1);
    expect(Math.abs((back?.x ?? 0) - (caption?.x ?? 99))).toBeLessThanOrEqual(1);
    expect(Math.abs((h1?.x ?? 0) - (meta?.x ?? 99))).toBeLessThanOrEqual(1);
  });

  test('an empty name moves nothing: the field keeps its height', async ({ page }) => {
    await openCourse(page);
    const firstSheet = list(page).locator('.sheet').first();
    const before = await firstSheet.boundingBox();
    const field = await page.locator('.title-box').boundingBox();
    await page.locator('[data-action="more.open"]').tap();
    await page.getByRole('menu').locator('[data-action="course.rename"]').tap();
    const input = page.getByRole('textbox', { name: 'Name des Kurses' });
    await expect(input).toBeFocused();
    await page.keyboard.press('Control+A');
    await page.keyboard.press('Backspace');
    await expect(input).toHaveValue('');
    expect((await firstSheet.boundingBox())?.y).toBeCloseTo(before?.y ?? 0, 0);
    await page.keyboard.press('Enter');
    await expect(page.getByText('Gib dem Kurs einen Namen.')).toBeVisible();
    expect((await firstSheet.boundingBox())?.y).toBeCloseTo(before?.y ?? 0, 0);
    expect((await page.locator('.title-box').boundingBox())?.height).toBeCloseTo(
      field?.height ?? 0,
      0,
    );
  });
});

for (const { width, height, touch } of [
  { width: 412, height: 915, touch: true },
  { width: 800, height: 1280, touch: true },
  { width: 1280, height: 800, touch: false },
]) {
  test.describe(`Kurs at ${width} × ${height}`, () => {
    test.use({ locale: 'de-DE', viewport: { width, height }, hasTouch: touch });

    test('Kurs in den Papierkorb has the normal text colour (E1: not destructive)', async ({
      page,
    }) => {
      await openCourse(page);
      await page.locator('[data-action="more.open"]').click();
      const menu = page.getByRole('menu');
      const colour = (name: string) =>
        menu.getByRole('menuitem', { name }).evaluate((el) => getComputedStyle(el).color);
      expect(await colour('Kurs in den Papierkorb')).toBe(await colour('Umbenennen'));
    });

    test('the newest lecture’s caption reads as a section header above the tile titles', async ({
      page,
    }) => {
      await openCourse(page);
      const size = (text: string) =>
        list(page)
          .getByText(text, { exact: true })
          .evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
      expect(await size('Vorlesung 8')).toBeGreaterThan(await size('Vorlesung 7'));
    });
  });
}

// Round of 23 December 2026: the name stood 8 to 24 px lower than the titles of the Bibliothek and
// the Einstellungen, and the line under it 8 px away.
for (const { width, height, touch } of [
  { width: 412, height: 915, touch: true },
  { width: 800, height: 1280, touch: true },
  { width: 1280, height: 800, touch: false },
]) {
  test.describe(`Kurs header at ${width} × ${height}`, () => {
    test.use({ locale: 'de-DE', viewport: { width, height }, hasTouch: touch });

    test('the header is as high as in the Bibliothek, the count close under the name', async ({
      page,
    }) => {
      await page.goto('/?mock=demo');
      await expect(page.locator('.screen-row').first()).toBeVisible();
      const middle = async () => {
        const h1 = await page.getByRole('heading', { level: 1 }).boundingBox();
        return (h1?.y ?? 0) + (h1?.height ?? 0) / 2;
      };
      const library = await middle();
      const top = await page.locator('.screen-header').boundingBox();
      await openCourse(page);
      expect(Math.abs((await middle()) - library)).toBeLessThanOrEqual(1);
      // Medium and expanded: one more pixel for the hairline of the scrolled header.
      const own = (await page.locator('.screen-header').boundingBox())?.height ?? 0;
      expect(Math.abs(own - (top?.height ?? 0))).toBeLessThanOrEqual(1);
      const meta = page.locator('p.meta');
      await expect(meta).toHaveText('8 Vorlesungen');
      const h1 = await page.getByRole('heading', { level: 1 }).boundingBox();
      const line = await meta.boundingBox();
      expect((line?.y ?? 0) - ((h1?.y ?? 0) + (h1?.height ?? 0))).toBeLessThanOrEqual(12);
    });
  });
}
