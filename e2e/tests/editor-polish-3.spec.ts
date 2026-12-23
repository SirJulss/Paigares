// Fresh beauty round of 13 December 2026, loop 2 of the editor. Each test failed before its fix:
// the phone named nothing of what is open, ⋮ kept the pressed look beside the selection
// toolbar's own pressed Lasso, and the zoom took three rows of ⋮.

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

test.describe('phone, 412x915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true });

  test('the page indicator names the lecture', async ({ page }) => {
    await openLecture(page);
    await page.locator('.stage').hover();
    await page.mouse.wheel(0, 300);
    await expect(page.locator('.indicator')).toHaveText(/^Vorlesung \d+, Seite \d+ von \d+$/);
  });

  test('⋮ shows the Lasso until there is a selection, which shows it itself', async ({ page }) => {
    await openLecture(page);
    const more = page.locator('[data-action="more.open"]');
    await more.click();
    await page.getByRole('menu').locator('[data-action="tool.lasso"]').click();
    await expect(more).toHaveClass(/active/);
    const box = await page.locator('.stage').boundingBox();
    if (!box) throw new Error('no stage');
    const at = (fx: number, fy: number) =>
      [box.x + fx * box.width, box.y + fy * box.width] as const;
    const start = at(0.06, 0.08);
    await page.mouse.move(...start);
    await page.mouse.down();
    for (const p of [at(0.62, 0.08), at(0.62, 0.4), at(0.06, 0.4), start]) {
      await page.mouse.move(...p, { steps: 6 });
    }
    await page.mouse.up();
    await expect(page.locator('.selection[role="toolbar"]')).toBeVisible();
    await expect(more).not.toHaveClass(/active/);
  });

  test('⋮ holds the zoom in one row', async ({ page }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    const ys = await Promise.all(
      ['zoom.out', 'zoom.fit', 'zoom.in'].map(async (id) => {
        const b = await menu.locator(`[data-action="${id}"]`).boundingBox();
        if (!b) throw new Error(`no ${id}`);
        expect(b.height).toBeGreaterThanOrEqual(48);
        return Math.round(b.y);
      }),
    );
    expect(new Set(ys).size).toBe(1);
    await expect(menu.getByRole('menuitem', { name: 'Vergrößern' })).toBeVisible();
    // Seitenbreite runs from the row, and the row stays for the next step.
    await menu.locator('[data-action="zoom.in"]').click();
    const larger = await menu.locator('.row .value').textContent();
    await menu.locator('[data-action="zoom.fit"]').click();
    await expect(menu.locator('.row .value')).not.toHaveText(larger ?? '');
    await expect(menu).toBeVisible();
  });
});
