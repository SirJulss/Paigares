// Menus and popovers inside the window, round of 23 December 2026. On a phone held sideways
// (915x412) ⋮ was 491 px tall, so Reinschrift and Lasso lay outside the window, and nothing
// scrolled; with a mouse, popovers and ⋮ covered the lower 4 px of the bar; and a menu let the page
// behind it scroll. The three rules live in Floating.svelte, so they hold for every menu.

import { expect, test, type Locator, type Page } from '@playwright/test';
import { stillShot } from './editor-probe';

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

const button = (page: Page, id: string) => page.locator(`.bar [data-action="${id}"]`);

/** Whether a tap in the middle of `target` hits it: inside the window and not cut off. */
const hit = (target: Locator) =>
  target.evaluate((el) => {
    const box = el.getBoundingClientRect();
    const at = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
    return el.contains(at);
  });

const boxOf = async (target: Locator) => {
  const box = await target.boundingBox();
  if (!box) throw new Error('no box');
  return box;
};

/** The panel lies between the window's top edge and the bottom bar. */
async function expectAboveBar(page: Page, panel: Locator) {
  const box = await boxOf(panel);
  const bar = await boxOf(page.locator('.bar[role="toolbar"]'));
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(bar.y);
}

/** One finger drags over the height of `panel`, down or up, and scrolls what is in it. */
async function swipe(page: Page, panel: Locator, way: 'down' | 'up') {
  const box = await boxOf(panel);
  const cdp = await page.context().newCDPSession(page);
  const ends = [box.y + 16, box.y + box.height - 16];
  const [from = 0, to = 0] = way === 'down' ? ends : ends.reverse();
  // In the padding at the panel's edge, beside its controls.
  const at = (y: number) => [{ x: box.x + 8, y }];
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(from) });
  for (let i = 1; i <= 10; i++) {
    const touchPoints = at(from + ((to - from) * i) / 10);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints });
    await page.waitForTimeout(16);
  }
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}

test.describe('a phone held sideways, 915x412', () => {
  test.use({ viewport: { width: 915, height: 412 }, hasTouch: true });

  test('the arrow keys bring every entry of ⋮ into view', async ({ page }) => {
    await openLecture(page);
    await button(page, 'more.open').click();
    const menu = page.getByRole('menu');
    await expectAboveBar(page, menu);
    // ⋮ opens upward: the focus starts at the entry next to the button.
    const lasso = menu.locator('[data-action="tool.lasso"]');
    await expect(lasso).toBeFocused();
    expect(await hit(lasso)).toBe(true);
    const count = await menu.locator('[role^="menuitem"]').count();
    expect(count).toBeGreaterThan(8);
    const seen = new Set<string | null>();
    for (let i = 0; i < count; i++) {
      await page.keyboard.press('ArrowUp');
      const focused = menu.locator(':focus');
      seen.add(await focused.getAttribute('data-action'));
      expect(await hit(focused)).toBe(true);
    }
    expect(seen.size).toBe(count);
    expect(seen).toContain('view.typeset');
    // Home and End reach the two ends.
    await page.keyboard.press('Home');
    expect(await hit(menu.locator('[role^="menuitem"]').first())).toBe(true);
    await page.keyboard.press('End');
    expect(await hit(lasso)).toBe(true);
  });

  test('a finger scrolls ⋮ from Lasso to its other end, and the page stays', async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== 'chromium', 'touch scroll through CDP');
    await openLecture(page);
    await button(page, 'more.open').click();
    const menu = page.getByRole('menu');
    // The page beside the menu.
    const beside = { x: 60, y: 20, width: 400, height: 280 };
    const before = await stillShot(page, beside);
    const lasso = menu.locator('[data-action="tool.lasso"]');
    const typeset = menu.locator('[data-action="view.typeset"]');
    const far = menu.locator('[role^="menuitem"]').first();
    expect(await hit(lasso)).toBe(true);
    expect(await hit(typeset)).toBe(true);
    expect(await hit(far)).toBe(false);
    // An arrow at the edge that hides more, and only there.
    const above = menu.locator('.more.above');
    const below = menu.locator('.more.below');
    await expect(above).toBeVisible();
    await expect(below).toBeHidden();
    await swipe(page, menu, 'down');
    await expect.poll(() => hit(far)).toBe(true);
    await expect(above).toBeHidden();
    await expect(below).toBeVisible();
    await swipe(page, menu, 'up');
    await expect.poll(() => hit(lasso)).toBe(true);
    expect((await stillShot(page, beside)).equals(before)).toBe(true);
    await typeset.tap();
    await expect(menu).toBeHidden();
  });

  // The popover needs 308 px: it fits at 412 and scrolls where the browser's own bars leave less.
  for (const height of [412, 300]) {
    test(`the Stift popover stays in a window ${height} px high, the width in reach`, async ({
      page,
      browserName,
    }) => {
      await page.setViewportSize({ width: 915, height });
      await openLecture(page);
      await button(page, 'pen.main').click();
      const popover = page.getByRole('dialog', { name: 'Stift anpassen' });
      await expect(popover).toBeVisible();
      await expectAboveBar(page, popover);
      const width = popover.getByRole('slider', { name: 'Breite' });
      const kind = popover.locator('label').filter({ hasText: 'Füller' });
      expect(await hit(kind)).toBe(true);
      await width.focus();
      expect(await hit(width)).toBe(true);
      if (browserName !== 'chromium') return;
      await swipe(page, popover, 'down');
      await expect.poll(() => hit(kind)).toBe(true);
      await swipe(page, popover, 'up');
      await expect.poll(() => hit(width)).toBe(true);
    });
  }

  test('⋮ follows when the phone turns', async ({ page }) => {
    await openLecture(page);
    await button(page, 'more.open').click();
    const menu = page.getByRole('menu');
    const content = menu.locator('.content');
    const scrolls = () => content.evaluate((el) => el.scrollHeight > el.clientHeight);
    expect(await scrolls()).toBe(true);
    await page.setViewportSize({ width: 412, height: 915 });
    await expect.poll(scrolls).toBe(false);
    await expectAboveBar(page, menu);
    await page.setViewportSize({ width: 915, height: 412 });
    await expect.poll(scrolls).toBe(true);
    await expectAboveBar(page, menu);
    expect(await hit(menu.locator('[data-action="tool.lasso"]'))).toBe(true);
  });
});

for (const { width, height, touch } of [
  { width: 1280, height: 800, touch: false },
  { width: 800, height: 1280, touch: true },
]) {
  test.describe(`${width}x${height}`, () => {
    test.use({ viewport: { width, height }, hasTouch: touch });

    test('popovers and ⋮ start below the bar', async ({ page }) => {
      await openLecture(page);
      const bar = await boxOf(page.locator('.bar[role="toolbar"]'));
      const panel = page.locator('[role="menu"], [role="dialog"]');
      for (const id of ['more.open', 'pen.main', 'pen.marker', 'tool.eraser']) {
        if (id === 'pen.marker' || id === 'tool.eraser') await button(page, id).click();
        await button(page, id).click();
        await expect(panel).toBeVisible();
        expect((await boxOf(panel)).y, id).toBeGreaterThanOrEqual(bar.y + bar.height);
        await page.keyboard.press('Escape');
        await expect(panel).toBeHidden();
      }
    });
  });
}

test.describe('Kurs, 1280x500 with a mouse', () => {
  test.use({ viewport: { width: 1280, height: 500 } });

  test('the wheel over ⋮ does not scroll the page behind it', async ({ page }) => {
    await page.goto('/?mock=demo');
    await page.locator('.screen-row').first().click();
    await page.locator('.screen-header [data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    const box = await boxOf(menu);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, 300);
    await page.waitForTimeout(300);
    expect(await page.evaluate(() => scrollY)).toBe(0);
    // The page does scroll beside it.
    await page.keyboard.press('Escape');
    await page.mouse.move(200, 400);
    await page.mouse.wheel(0, 300);
    await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(0);
  });
});

test.describe('the narrowest medium window, 600 px', () => {
  test.use({ viewport: { width: 600, height: 960 }, hasTouch: true });

  test('‹ shows no name where only a letter of it would fit', async ({ page }) => {
    await openLecture(page);
    const back = page.locator('.back-named');
    await expect(back.locator('.course-name')).toBeHidden();
    await expect(back).toHaveAccessibleName('Theoretische Informatik, zurück');
    await page.setViewportSize({ width: 660, height: 960 });
    await expect(back.locator('.course-name')).toBeVisible();
  });
});
