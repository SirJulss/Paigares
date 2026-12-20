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

// Bar round of 20 December 2026, polish loop 1: the skeleton showed four pen rows, full-width
// controls and two theme fields, so the page jumped when the preferences came; the Stiftart
// segments had icons here and none in the editor; the error state offered a plain button where
// the editor offers a filled one.
test.describe('Einstellungen, bar round polish 1', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('the skeleton takes the ready layout, so nothing moves', async ({ page }) => {
    await page.goto('/?mock=demo&latency=1500#/settings');
    await expect(page.locator('.loading[aria-busy="true"]')).toBeVisible({ timeout: 1000 });
    const boxes = (selector: string) =>
      page.locator(selector).evaluateAll((els) =>
        els.map((el) => {
          const r = el.getBoundingClientRect();
          return { x: r.x, y: r.y, width: r.width, height: r.height };
        }),
      );
    const sections = await boxes('.loading > .section');
    const controls = await boxes('.loading .sk-segments');
    const rows = await boxes('.loading .sk-rows');
    await expect(page.locator('.pen-row').first()).toBeVisible({ timeout: 10_000 });
    const ready = (await boxes('main section.section')).slice(0, 3);
    const tracks = (await boxes('.segmented .track')).slice(0, 2);
    const card = await boxes('ul.pens');
    expect(sections).toHaveLength(3);
    // Darstellung and Sprache whole, Schreiben where it starts (the skeleton stops at its card).
    for (const [i, s] of sections.entries()) {
      expect(Math.abs(s.y - (ready[i]?.y ?? 0)), `section ${i}`).toBeLessThanOrEqual(1);
      if (i < 2) {
        expect(Math.abs(s.height - (ready[i]?.height ?? 0)), `section ${i}`).toBeLessThanOrEqual(1);
      }
    }
    // The segmented controls at their real width: their hairlines between segments aside.
    for (const [i, c] of controls.entries()) {
      expect(Math.abs(c.width - (tracks[i]?.width ?? 0)), `control ${i}`).toBeLessThanOrEqual(3);
      expect(Math.abs(c.height - (tracks[i]?.height ?? 0)), `control ${i}`).toBeLessThanOrEqual(1);
    }
    // Two rows, Stift and Textmarker, in the card's place.
    expect(Math.abs((rows[0]?.y ?? 0) - (card[0]?.y ?? 0))).toBeLessThanOrEqual(1);
    expect(Math.abs((rows[0]?.height ?? 0) - (card[0]?.height ?? 0))).toBeLessThanOrEqual(1);
  });

  test('the Stiftart segments show names only, as in the editor', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await page.locator('.pen-row').first().click();
    const editor = page.locator('.pen-editor');
    await expect(editor.locator('.kind')).toHaveText(['Füller', 'Kugelschreiber', 'Bleistift']);
    await expect(editor.locator('.kind svg')).toHaveCount(0);
    await expect(editor.locator('.colour legend .value')).toHaveText('Tinte');
  });

  test('the error state names what failed and offers a filled Erneut versuchen', async ({
    page,
  }) => {
    await page.goto('/?mock=fail#/settings');
    const alert = page.getByRole('alert');
    await expect(
      alert.getByRole('heading', { name: 'Die Einstellungen ließen sich nicht laden' }),
    ).toBeVisible();
    await expect(alert).toContainText('Deine Notizen sind auf diesem Gerät sicher.');
    await expect(alert.getByRole('button', { name: 'Erneut versuchen' })).toHaveClass(/primary/);
  });
});
