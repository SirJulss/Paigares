// Ansicht until Test 3 (plan, "Ansicht bis Test 3", owner's decision of 13 December 2026): the
// editor's bar has no Ansicht at any width; Seitenübersicht and the zoom row are the first groups
// of ⋮ on medium and expanded, as they sit in ⋮ on phones already. Failed on the old code, where
// the bar on 800x1280 and 1280x800 had Ansicht and ⋮ held neither the zoom nor the overview.
// Since Test 3 the Reinschrift button stands where Ansicht stood (owner decision 4 of
// 19 December 2026), and V opens its panel, never a menu.

import { expect, test, type Page } from '@playwright/test';

test.use({ locale: 'de-DE' });

async function openLecture(page: Page) {
  await page.goto('/?mock=demo');
  await page.locator('.screen-row').first().click();
  await page
    .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
    .first()
    .click();
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
}

for (const viewport of [
  { width: 1280, height: 800 },
  { width: 800, height: 1280 },
]) {
  test.describe(`${viewport.width}x${viewport.height}`, () => {
    test.use({ viewport });

    test('the bar has no Ansicht; ⋮ starts with Seitenübersicht and the zoom row', async ({
      page,
    }) => {
      await openLecture(page);
      await expect(page.locator('.bar [data-action="view.menu"]')).toHaveCount(0);
      // ‹ Kurs, Stift, Textmarker, Radierer, Lasso, Rückgängig, +, Reinschrift, ⋮ (owner
      // decisions of 19 December 2026).
      await expect(page.locator('.bar [data-place="bar"]')).toHaveCount(9);
      await expect(page.locator('.bar [data-place="bar"]').nth(-2)).toHaveAttribute(
        'data-action',
        'view.typeset',
      );

      await page.locator('[data-action="more.open"]').click();
      const menu = page.getByRole('menu');
      const ids = await menu
        .locator('[data-action]')
        .evaluateAll((els) => els.map((el) => el.getAttribute('data-action')));
      expect(ids.slice(0, 4)).toEqual(['view.pages', 'zoom.out', 'zoom.fit', 'zoom.in']);
      await expect(menu.getByRole('menuitem', { name: /^Seitenübersicht/ })).toBeVisible();
      await expect(menu.getByRole('menuitem', { name: 'Verkleinern' })).toBeVisible();
      await expect(menu.getByRole('menuitem', { name: 'Seitenbreite' })).toBeVisible();
      await expect(menu.getByRole('menuitem', { name: 'Vergrößern' })).toBeVisible();
      // The zoom is one row, as on phones.
      const ys = await Promise.all(
        ['zoom.out', 'zoom.fit', 'zoom.in'].map(async (id) => {
          const b = await menu.locator(`[data-action="${id}"]`).boundingBox();
          if (!b) throw new Error(`no ${id}`);
          return Math.round(b.y);
        }),
      );
      expect(new Set(ys).size).toBe(1);

      // Seitenübersicht runs from ⋮.
      await menu.locator('[data-action="view.pages"]').click();
      await expect(page.locator('dialog[open] .page').first()).toBeVisible();
    });

    test('V opens no menu but the Reinschrift; G opens the page overview', async ({ page }) => {
      await openLecture(page);
      await page.keyboard.press('v');
      await expect(page.getByRole('menu')).toHaveCount(0);
      await expect(page.getByRole('region', { name: 'Reinschrift' })).toBeVisible();
      await page.keyboard.press('v');
      await page.keyboard.press('g');
      await expect(page.locator('dialog[open] .page').first()).toBeVisible();
    });
  });
}
