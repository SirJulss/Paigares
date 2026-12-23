// Round of 23 December 2026 on the editor bar. Each test failed before its fix: the active tool
// turned grey after a tap, because the popover's open state painted over its tint; the Stift's dot
// showed the light ink of the dark theme over a slide, where the ink lands dark; ⋮ closed after
// every zoom step and never said the zoom; "Mit dem Finger schreiben" was unchecked on a device
// where a finger writes; and nothing told a screen reader which page is in view.

import { expect, test, type Page } from '@playwright/test';
import { core } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

async function openLecture(page: Page) {
  await page.goto('/?mock=demo');
  await page.locator('.screen-row').first().click();
  await page
    .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
    .first()
    .click();
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
}

const menuOf = (page: Page) => page.getByRole('menu');

test('the active tool keeps its tint while its popover is open', async ({ page }) => {
  await openLecture(page);
  const stift = page.locator('.bar [data-action="pen.main"]');
  const fill = () => stift.evaluate((el) => getComputedStyle(el).backgroundColor);
  const tint = await fill();
  await stift.click();
  await expect(page.getByRole('dialog', { name: 'Stift anpassen' })).toBeVisible();
  await page.mouse.move(640, 600);
  await expect.poll(fill).toBe(tint);
});

test('the zoom row counts and keeps ⋮ open for the next step', async ({ page }) => {
  await openLecture(page);
  await page.locator('[data-action="more.open"]').click();
  const value = menuOf(page).locator('.row .value');
  const percent = async () => Number.parseInt((await value.textContent()) ?? '', 10);
  const before = await percent();
  expect(before).toBeGreaterThan(0);
  const plus = menuOf(page).locator('[data-action="zoom.in"]');
  await plus.click();
  // One step is 1.25; the row rounds.
  await expect.poll(async () => Math.abs((await percent()) - before * 1.25)).toBeLessThan(2);
  // The keyboard stays on the button too.
  await expect(plus).toBeFocused();
  await page.keyboard.press('Enter');
  await expect.poll(percent).toBeGreaterThan(Math.round(before * 1.5));
  await expect(plus).toBeFocused();
  const now = await percent();
  await expect(menuOf(page).getByRole('group', { name: `Zoom ${now} %` })).toBeVisible();
  // A screen reader hears the step.
  await expect(page.locator('[aria-live="polite"]').filter({ hasText: 'Zoom' })).toHaveText(
    `Zoom ${now} %`,
  );
});

test('“Mit dem Finger schreiben” is checked where a finger writes, and can be taken away', async ({
  page,
}) => {
  await openLecture(page);
  const prefs = () => core<{ finger_mode: string; pen_seen: boolean }>(page, 'prefs.get');
  // A device that has not seen a pen: `auto` lets the finger write.
  expect(await prefs()).toMatchObject({ finger_mode: 'auto', pen_seen: false });
  const more = page.locator('[data-action="more.open"]');
  const finger = menuOf(page).getByRole('menuitemcheckbox', { name: 'Mit dem Finger schreiben' });
  await more.click();
  await expect(finger).toBeChecked();
  await finger.click();
  await more.click();
  await expect(finger).not.toBeChecked();
  await finger.click();
  await more.click();
  await expect(finger).toBeChecked();
  expect(await prefs()).toMatchObject({ finger_mode: 'on' });
});

test('a screen reader hears the page once a scroll has come to rest', async ({ page }) => {
  await openLecture(page);
  const place = page.locator('#editor-place');
  await expect(place).toHaveAttribute('aria-live', 'polite');
  await expect(place).toHaveText(/^Vorlesung \d+, Seite \d+ von \d+$/);
  const first = await place.textContent();
  await page.mouse.move(640, 400);
  await page.mouse.wheel(0, 6000);
  await expect(place).not.toHaveText(first ?? '');
  // The stage points to it.
  await expect(page.locator('.stage')).toHaveAttribute('aria-describedby', 'editor-place');
});

test.describe('dark theme', () => {
  test.use({ colorScheme: 'dark' });

  test('the Stift’s dot shows the dark ink over a slide and the light ink over paper', async ({
    page,
  }) => {
    await openLecture(page);
    const dot = page.locator('.bar [data-action="pen.main"] .dot');
    const colour = () => dot.evaluate((el) => getComputedStyle(el).backgroundColor);
    const inkOn = (paper: 'light' | 'dark') =>
      page.evaluate((paper) => {
        const probe = document.createElement('span');
        probe.dataset['paper'] = paper;
        probe.style.color = 'var(--ink-ink)';
        document.body.append(probe);
        const ink = getComputedStyle(probe).color;
        probe.remove();
        return ink;
      }, paper);
    const [onLight, onDark] = [await inkOn('light'), await inkOn('dark')];
    expect(onLight).not.toBe(onDark);
    expect(await colour()).toBe(onDark);

    await page.locator('[data-action="insert.sheet"]').click();
    const toast = page.locator('.toast');
    await expect(toast).toContainText('12 Seiten', { timeout: 15_000 });
    await toast.getByRole('button', { name: 'Öffnen' }).click();
    await expect.poll(colour).toBe(onLight);
    // Past the last slide the empty page has the theme's own paper again.
    await page.mouse.move(640, 400);
    await page.mouse.wheel(0, 100_000);
    await expect.poll(colour).toBe(onDark);
  });
});
