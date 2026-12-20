// Einstellungen (docs/screens/settings.md): the loading state keeps its header, a pen change
// saves, the pen rows show the highlighter's bright base colour (owner decision E8) and the
// English summaries are sentence case.

import AxeBuilder from '@axe-core/playwright';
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

test.describe('Einstellungen, Stift und Textmarker', () => {
  test.use({ locale: 'de-DE' });

  test('two rows, the Stift and the Textmarker', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await expect(page.getByRole('heading', { name: 'Stift und Textmarker' })).toBeVisible();
    await expect(page.locator('.pen-name')).toHaveText(['Stift', 'Textmarker']);
    await expect(page.locator('.pen-meta')).toHaveText(['Füller, Tinte', 'Gelb']);
  });

  test('the Textmarker’s editor has its five colours and no Stiftart', async ({ page }) => {
    const errors = watchErrors(page);
    await page.goto('/?mock=demo#/settings');
    const row = page.locator('.pen-row').nth(1);
    await row.click();
    const editor = page.locator('.pen-editor');
    await expect(editor.getByText('Stiftart')).toHaveCount(0);
    await expect(editor.locator('.swatch')).toHaveCount(5);
    await editor.getByRole('radio', { name: 'Pink' }).check();
    await expect(row.locator('.pen-meta')).toHaveText('Pink');
    await expect(page.getByRole('alert')).toHaveCount(0);
    expect(errors).toEqual([]);
  });

  test('changing the Stift’s colour saves it', async ({ page }) => {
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
    await expect(page.locator('.pen-name')).toHaveText(['Pen', 'Highlighter']);
    await expect(page.locator('.pen-meta')).toHaveText(['Fountain pen, ink', 'Yellow']);
  });
});

test.describe('Einstellungen, polish round 1', () => {
  test.use({ locale: 'de-DE' });

  test('the loading state has no serious axe finding', async ({ page }) => {
    await page.goto('/?mock=demo&latency=1500#/settings');
    await expect(page.locator('.loading[aria-busy="true"]')).toBeVisible({ timeout: 1000 });
    const { violations } = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    const serious = violations.filter((v) => v.impact === 'serious' || v.impact === 'critical');
    expect(serious.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
  });

  test('only the theme the chosen appearance uses is offered', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const light = page.getByLabel('Helles Thema');
    const dark = page.getByLabel('Dunkles Thema');
    await expect(light).toBeVisible();
    await expect(dark).toBeVisible();
    await page.getByRole('radio', { name: 'Hell', exact: true }).check();
    await expect(light).toBeVisible();
    await expect(dark).toHaveCount(0);
    await page.getByRole('radio', { name: 'Dunkel', exact: true }).check();
    await expect(dark).toBeVisible();
    await expect(light).toHaveCount(0);
  });

  test('the theme swatch sits inside its field', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const field = await page.getByLabel('Helles Thema').boundingBox();
    const sample = await page.locator('.sample').first().boundingBox();
    expect(field && sample).toBeTruthy();
    if (!field || !sample) return;
    expect(sample.x).toBeGreaterThanOrEqual(field.x);
    expect(sample.x + sample.width).toBeLessThanOrEqual(field.x + field.width);
    expect(sample.y).toBeGreaterThanOrEqual(field.y);
    expect(sample.y + sample.height).toBeLessThanOrEqual(field.y + field.height);
  });
});

test.describe('Einstellungen in a Linux browser', () => {
  test.use({
    locale: 'de-DE',
    userAgent:
      'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36',
  });

  // Only the desktop app on Linux runs the pen helper; a Linux browser has nothing to set.
  test('the Linux pen helper stays hidden (polish round 1)', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await expect(page.getByText('Mit dem Finger schreiben')).toBeVisible();
    await expect(page.getByText('Linux-Stifthelfer')).toHaveCount(0);
  });
});
