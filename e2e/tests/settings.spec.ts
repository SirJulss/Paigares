// Einstellungen (docs/screens/settings.md): the loading state keeps its header, a pen change
// saves, the pen rows show the highlighter's bright base colour (owner decision E8) and the
// English summaries are sentence case.

import { expect, test, type Page } from '@playwright/test';

/** Collects console errors and uncaught exceptions. */
function watchErrors(page: Page) {
  const errors: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  page.on('pageerror', (error) => errors.push(error.message));
  return errors;
}

test.describe('Einstellungen while the core is slow', () => {
  test.use({ locale: 'de-DE' });

  test('the header with ‹ and the title appear at once, then the skeleton', async ({ page }) => {
    // Every call waits 1.5 s; the session, the preferences and the screen's data each take one.
    await page.goto('/?mock=demo&latency=1500#/settings');
    await expect(page.getByRole('heading', { level: 1, name: 'Einstellungen' })).toBeVisible({
      timeout: 1000,
    });
    await expect(page.locator('[data-action="nav.back"]')).toBeVisible({ timeout: 1000 });
    await expect(page.locator('.loading[aria-busy="true"]')).toBeVisible({ timeout: 1000 });
    await expect(page.locator('.pen-row').first()).toBeVisible({ timeout: 10_000 });
    await expect(page.locator('.loading')).toHaveCount(0);
  });
});

test.describe('Einstellungen, pens', () => {
  test.use({ locale: 'de-DE' });

  test('changing a pen’s colour saves it', async ({ page }) => {
    const errors = watchErrors(page);
    await page.goto('/?mock=demo#/settings');
    const row = page.locator('.pen-row').nth(0);
    await expect(row.locator('.pen-meta')).toHaveText('Füller, Tinte');
    await row.click();
    await page.locator('.pen-editor').getByRole('radio', { name: 'Rot' }).check();
    await expect(row.locator('.pen-meta')).toHaveText('Füller, Rot');
    await expect(page.getByRole('alert')).toHaveCount(0);
    expect(errors).toEqual([]);
  });
});

test.describe('Einstellungen in dark mode', () => {
  test.use({ locale: 'de-DE', colorScheme: 'dark' });

  test('a highlighter’s dot shows its bright base colour and keeps its ring', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const dot = page.locator('.pen-row').nth(1).locator('.dot');
    const style = await dot.evaluate((el) => {
      const s = getComputedStyle(el);
      return { background: s.backgroundColor, ring: s.boxShadow };
    });
    // --hl-yellow-swatch, #ffd83d; the dark band itself is #514000.
    expect(style.background).toBe('rgb(255, 216, 61)');
    expect(style.ring).not.toBe('none');
  });
});

test.describe('Settings in English', () => {
  test.use({ locale: 'en-GB' });

  test('pen summaries are sentence case', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await expect(page.locator('.pen-meta')).toHaveText([
      'Fountain pen, ink',
      'Highlighter, yellow',
      'Fountain pen, blue',
      'Ballpoint, red',
    ]);
  });
});
