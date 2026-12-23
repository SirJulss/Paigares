// Toasts at the bottom (plan, "Hinweise unten", 13 December 2026) and the ⋮ points of the short
// editor round of that day (docs/reviews/editor/2026-12-13-3/). Each test failed on the old
// code: the trash toast opened at the top centre over the first lines of handwriting on 800x1280,
// 1280x800 and R1; the zoom row showed no shortcut; and Vorlesung in den Papierkorb sat directly
// under Seite in den Papierkorb.
//
// The zoom row changed with polish loop 2 of the editor bar (docs/reviews/editor/2026-12-20/
// polish-2.md, finding 4): both raters read a Seitenbreite set flush with the other rows' text as
// the row's name, and its Strg+0 stood apart from the shortcut column. Its shortcut is in its
// tooltip since, like those of − and +. The round of 23 December 2026 took the frames away and put
// the percentage between − and +, with Seitenbreite at the end of the row.

import { expect, test, type Locator, type Page } from '@playwright/test';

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

async function boxOf(locator: Locator) {
  const box = await locator.boundingBox();
  if (!box) throw new Error('no box');
  return box;
}

/**
 * − 100 % + Seitenbreite reads as one even row: the first icon in the icon column, the percentage
 * centred between two equal buttons, the label ending where the other rows end, one height.
 */
async function expectEvenZoomRow(menu: Locator) {
  const [out, fit, plus, label, value, icon, column, end] = await Promise.all([
    boxOf(menu.locator('[data-action="zoom.out"]')),
    boxOf(menu.locator('[data-action="zoom.fit"]')),
    boxOf(menu.locator('[data-action="zoom.in"]')),
    boxOf(menu.locator('[data-action="zoom.fit"] .text')),
    boxOf(menu.locator('.row .value')),
    boxOf(menu.locator('[data-action="zoom.out"] svg')),
    boxOf(menu.locator('[data-action="view.pages"] svg')),
    boxOf(menu.locator('[data-action="input.finger"] .check')),
  ]);
  const near = (a: number, b: number, what: string) =>
    expect(Math.abs(a - b), what).toBeLessThanOrEqual(0.5);
  near(icon.x, column.x, 'the icon column');
  near(label.x + label.width, end.x + end.width, 'the end of the rows');
  near(value.x - (out.x + out.width), plus.x - (value.x + value.width), 'the gaps');
  near(out.width, plus.width, 'the icon buttons');
  for (const b of [fit, plus]) {
    near(b.y, out.y, 'one line');
    near(b.height, out.height, 'one height');
  }
}

/** Where the bar's controls and the page stack are: nothing of it may move for a toast. */
async function layout(page: Page) {
  return page.evaluate(() =>
    [...document.querySelectorAll('.bar [data-action], .stage')].map((el) => {
      const r = el.getBoundingClientRect();
      return [el.getAttribute('data-action') ?? 'stage', r.x, r.y, r.width, r.height];
    }),
  );
}

async function trashPage(page: Page) {
  await page.locator('[data-action="more.open"]').click();
  await page.getByRole('menu').locator('[data-action="page.trash"]').click();
  const toast = page.locator('.toast');
  await expect(toast).toContainText('liegt im Papierkorb.');
  return toast;
}

for (const viewport of [
  { width: 1280, height: 800 },
  { width: 800, height: 1280 },
  { width: 1920, height: 1080 },
]) {
  test.describe(`${viewport.width}x${viewport.height}, no bottom bar`, () => {
    test.use({ viewport });

    test('the trash toast sits at the bottom centre, off the top of the page', async ({ page }) => {
      await openLecture(page);
      const before = await layout(page);
      const toast = await trashPage(page);
      const box = await boxOf(toast);
      // In the lower part of the window, just above its bottom edge (16 px, no safe area here).
      expect(box.y).toBeGreaterThan(viewport.height / 2);
      expect(viewport.height - (box.y + box.height)).toBeGreaterThanOrEqual(15);
      expect(viewport.height - (box.y + box.height)).toBeLessThanOrEqual(24);
      // Centred.
      expect(Math.abs(box.x + box.width / 2 - viewport.width / 2)).toBeLessThanOrEqual(1);
      // The top of the page, under the bar, stays clear.
      const bar = await boxOf(page.getByRole('toolbar', { name: 'Werkzeuge' }));
      expect(box.y).toBeGreaterThan(bar.y + bar.height + 200);
      // Nothing else moved.
      expect(await layout(page)).toEqual(before);
    });
  });
}

test.describe('412x915 with touch, bottom bar', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true });

  test('the trash toast sits just above the bottom bar', async ({ page }) => {
    await openLecture(page);
    const before = await layout(page);
    const toast = await trashPage(page);
    const box = await boxOf(toast);
    const bar = await boxOf(page.getByRole('toolbar', { name: 'Werkzeuge' }));
    expect(box.y + box.height).toBeLessThanOrEqual(bar.y);
    expect(bar.y - (box.y + box.height)).toBeLessThanOrEqual(12);
    expect(await layout(page)).toEqual(before);
  });

  test('the zoom row is one even row, its icon and its label on the edges of the others', async ({
    page,
  }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    await expectEvenZoomRow(menu);
    // The rows without a frame keep one text edge.
    const textX = async (id: string) =>
      (await boxOf(menu.locator(`[data-action="${id}"] .text`))).x;
    const edge = await textX('view.pages');
    for (const id of ['input.finger', 'page.trash', 'app.settings']) {
      expect(Math.abs((await textX(id)) - edge), id).toBeLessThanOrEqual(0.5);
    }
  });
});

test.describe('1280x800 with a mouse', () => {
  test.use({ viewport: { width: 1280, height: 800 } });

  test('the zoom row tells its three shortcuts on hover and focus, never in the column', async ({
    page,
  }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    await expectEvenZoomRow(menu);
    // Seitenübersicht (G) keeps its shortcut in the column at the end of the rows; the zoom row
    // shows none there at rest.
    await expect(menu.locator('[data-action="view.pages"] kbd')).toBeVisible();
    const shortcuts = { 'zoom.out': 'Strg+-', 'zoom.fit': 'Strg+0', 'zoom.in': 'Strg+=' };
    for (const [id, shortcut] of Object.entries(shortcuts)) {
      const button = menu.locator(`[data-action="${id}"]`);
      const tip = button.locator('.tip');
      await expect(tip).toBeHidden();
      await button.hover();
      await expect(tip.locator('kbd')).toBeVisible();
      await expect(tip.locator('kbd')).toHaveText(shortcut);
      await expect(button).toHaveAttribute(
        'aria-keyshortcuts',
        shortcut.replace('Strg', 'Control'),
      );
    }
    // The keyboard gets them too: arrow keys go through the row.
    await page.mouse.move(0, 0);
    await menu.locator('[data-action="view.pages"]').focus();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowRight');
    await expect(menu.locator('[data-action="zoom.in"]')).toBeFocused();
    await page.keyboard.press('ArrowRight');
    await expect(menu.locator('[data-action="zoom.fit"]')).toBeFocused();
    await expect(menu.locator('[data-action="zoom.fit"] .tip kbd')).toBeVisible();
  });

  // Bar round of 20 December 2026: one separator only, before the two trash entries together at
  // the far end, Vorlesung in den Papierkorb last.
  test('⋮ ends with the two trash entries behind the one separator', async ({ page }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    const order = await menu
      .locator('[data-action], [role="separator"]')
      .evaluateAll((els) => els.map((el) => el.getAttribute('data-action') ?? '|'));
    expect(order.filter((id) => id === '|')).toHaveLength(1);
    expect(order.slice(-4)).toEqual(['app.settings', '|', 'page.trash', 'lecture.trash']);

    // The lecture still goes with an undo toast, at the bottom of the course.
    await menu.locator('[data-action="lecture.trash"]').click();
    const toast = page.locator('.toast');
    await expect(toast).toContainText('liegt im Papierkorb.');
    await expect(toast.getByRole('button', { name: 'Rückgängig' })).toBeVisible();
    expect((await boxOf(toast)).y).toBeGreaterThan(400);
  });
});
