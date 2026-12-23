// The Kurs screen after loop 2 of the fresh beauty round (docs/screens/course.md): the newest
// row shows single pages only (no stack on the phone), the sticky header gets its edge only while the sheets scroll under it, and the
// rename field has a visible commit (✓) and ‹ cancels it, for touch and pen too. Each test failed
// before its change.

import { expect, test, type Page } from '@playwright/test';

const FIRST = 'Theoretische Informatik';

async function openCourse(page: Page, name = FIRST) {
  await page.goto('/?mock=demo');
  await page.getByRole('link', { name: new RegExp(`^${name}`) }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
}

const list = (page: Page) => page.getByRole('list', { name: 'Vorlesungen' });
const sheet = (page: Page, n: number, lecture = 8) =>
  page.getByRole('link', { name: `Seite ${n} von Vorlesung ${lecture}` });

async function startRename(page: Page, tap: boolean) {
  await openCourse(page);
  const more = page.locator('[data-action="more.open"]');
  const item = page.getByRole('menu').locator('[data-action="course.rename"]');
  if (tap) {
    await more.tap();
    await item.tap();
  } else {
    await more.click();
    await item.click();
  }
  await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toBeFocused();
}

test.describe('Kurs on a phone, 412 × 915 with touch', () => {
  test.use({ locale: 'de-DE', viewport: { width: 412, height: 915 }, hasTouch: true });

  test('the newest row shows single pages, as on wider screens: no stack, no range', async ({
    page,
  }) => {
    await openCourse(page);
    await expect(sheet(page, 2)).toBeVisible();
    await expect(sheet(page, 3)).toBeVisible();
    await expect(list(page).getByText('Seiten 1–2')).toHaveCount(0);
    const edges = await list(page)
      .locator('li')
      .first()
      .locator('[data-edges]')
      .evaluateAll((els) => els.map((el) => el.getAttribute('data-edges')));
    expect(edges).toEqual(['0', '0']);
  });

  test('a visible ✓ in the field saves the name with a tap', async ({ page }) => {
    await startRename(page, true);
    const save = page.getByRole('button', { name: 'Umbenennen übernehmen' });
    await expect(save).toBeVisible();
    // Inside the field's frame.
    const box = await page.locator('.field').boundingBox();
    const s = await save.boundingBox();
    expect((s?.x ?? 0) + (s?.width ?? 0)).toBeLessThanOrEqual(
      (box?.x ?? 0) + (box?.width ?? 0) + 1,
    );
    // 48 px with touch.
    expect(s?.height ?? 0).toBeGreaterThanOrEqual(48);
    await page.keyboard.press('Control+A');
    await page.keyboard.type('Logik');
    await save.tap();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Logik');
    await expect(save).toHaveCount(0);
  });

  test('‹ cancels the rename and stays on the course: nothing is saved', async ({ page }) => {
    await startRename(page, true);
    await page.keyboard.press('Control+A');
    await page.keyboard.type('Ein anderer Name');
    await page.locator('[data-action="nav.back"]').tap();
    await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toHaveCount(0);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(FIRST);
  });

  // Round of 23 December 2026, loop 2: ✓ beside ⋮ broke the name into a second line, and the page
  // moved down by 8 px.
  test('the name keeps its width: ✓ takes the place of ⋮, and nothing moves', async ({ page }) => {
    await openCourse(page);
    const heading = page.getByRole('heading', { level: 1 });
    await expect(heading).toHaveText(FIRST);
    const sheet = page.locator('.newest .sheet').first();
    const name = await heading.boundingBox();
    const before = await sheet.boundingBox();
    const more = page.locator('[data-action="more.open"]');
    await more.tap();
    await page.getByRole('menuitem', { name: 'Umbenennen' }).tap();
    await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toBeFocused();
    await expect(more).toBeHidden();
    expect((await heading.boundingBox())?.height).toBe(name?.height);
    expect((await sheet.boundingBox())?.y).toBe(before?.y);
    await page.keyboard.press('Enter');
    await expect(more).toBeFocused();
  });

  test('an invalid name keeps the ✓ and the edit open', async ({ page }) => {
    await startRename(page, true);
    await page.keyboard.press('Control+A');
    await page.keyboard.press('Backspace');
    await page.getByRole('button', { name: 'Umbenennen übernehmen' }).tap();
    await expect(page.getByText('Gib dem Kurs einen Namen.')).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toBeVisible();
  });
});

for (const { width, height, touch } of [
  { width: 1280, height: 800, touch: false },
  { width: 1920, height: 1080, touch: true },
]) {
  test.describe(`Kurs at ${width} × ${height}`, () => {
    test.use({ locale: 'de-DE', viewport: { width, height }, hasTouch: touch });

    test('the rename field is as wide as the name, not the whole header', async ({ page }) => {
      await startRename(page, touch);
      const field = await page.locator('.field').boundingBox();
      const start = await page.locator('[data-action="lecture.start"]').boundingBox();
      // A short name leaves room between the field and Mitschreiben, which does not move.
      expect((start?.x ?? 0) - ((field?.x ?? 0) + (field?.width ?? 0))).toBeGreaterThan(100);
      await expect(page.getByRole('button', { name: 'Umbenennen übernehmen' })).toBeVisible();
    });
  });
}

for (const { width, height } of [
  { width: 800, height: 1280 },
  { width: 1280, height: 800 },
]) {
  test.describe(`Kurs sticky header at ${width} × ${height}`, () => {
    test.use({ locale: 'de-DE', viewport: { width, height } });

    test('the header gets its edge only while the sheets scroll under it', async ({ page }) => {
      await openCourse(page);
      const header = page.locator('.screen-header');
      // The edge is always 1 px wide and only its colour changes, so nothing moves.
      const edge = () =>
        header.evaluate((el) => {
          const style = getComputedStyle(el);
          return parseFloat(style.borderBottomWidth) >= 1 &&
            style.borderBottomColor !== 'rgba(0, 0, 0, 0)'
            ? 'shown'
            : 'none';
        });
      expect(await edge()).toBe('none');
      await page.evaluate(() => scrollTo({ top: 400 }));
      await expect.poll(edge).toBe('shown');
      await page.evaluate(() => scrollTo({ top: 0 }));
      await expect.poll(edge).toBe('none');
    });
  });
}
