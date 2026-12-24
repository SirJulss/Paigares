// Einstellungen (docs/screens/settings.md): the loading state keeps its header, a pen change
// saves, the pen rows show the highlighter's bright base colour (owner decision E8) and the
// English summaries are sentence case.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { edgeInThemes, mockOf } from './editor-probe';

/** The WebView of the Android app, as its user agent names it. */
const ANDROID =
  'Mozilla/5.0 (Linux; Android 16; Tablet) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 ' +
  'Chrome/143.0.0.0 Safari/537.36';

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
    await expect(page.locator('.pen-name')).toHaveText(['Stift', 'Textmarker']);
    // Bar round 2 of 20 December 2026: the sub-heading said what the two rows say.
    await expect(page.getByRole('heading', { name: 'Stift und Textmarker' })).toHaveCount(0);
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
    await expect(editor.locator('.colour legend .value')).toHaveText('Pink');
    await row.click();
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
    await row.click();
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

// Bar round 2 of 20 December 2026: opening Stift scrolled the title and Zurück off a phone's
// screen, an open row named its colour twice, Stiftart spanned the card while the other
// segmented controls hugged their names, and the five highlighter colours stood further apart
// than the seven inks.
test.describe('Einstellungen, bar round polish 2', () => {
  test.use({ locale: 'de-DE', viewport: { width: 412, height: 915 }, hasTouch: true });

  test('Zurück and the title stay on screen when a row opens further down', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    // A short window: the opened Stift has to scroll into view.
    await page.setViewportSize({ width: 412, height: 700 });
    await page.locator('.pen-row').nth(0).click();
    await expect(page.locator('.pen-editor')).toBeVisible();
    const back = await page.locator('[data-action="nav.back"]').boundingBox();
    const title = await page.getByRole('heading', { level: 1 }).boundingBox();
    expect(back?.y ?? -1).toBeGreaterThanOrEqual(0);
    expect(title?.y ?? -1).toBeGreaterThanOrEqual(0);
    // The row itself is not under the header.
    const row = await page.locator('.pen-row').nth(0).boundingBox();
    const header = await page.locator('.screen-header').boundingBox();
    expect(row?.y ?? 0).toBeGreaterThanOrEqual((header?.y ?? 0) + (header?.height ?? 0) - 0.5);
  });

  test('an open row names its colour once', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const row = page.locator('.pen-row').nth(1);
    await row.click();
    await expect(page.locator('.settings').getByText('Gelb', { exact: true })).toHaveCount(1);
  });

  test('Stiftart is as wide as its names, like Sprache', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await page.locator('.pen-row').nth(0).click();
    const kinds = page.locator('.pen-editor .kinds');
    const editor = await page.locator('.pen-editor .body').boundingBox();
    const box = await kinds.boundingBox();
    expect(box?.width ?? 0).toBeLessThan((editor?.width ?? 0) - 16);
    const fits = await kinds.evaluate((el) => el.scrollWidth <= el.clientWidth + 0.5);
    expect(fits).toBe(true);
  });

  test('the highlighter colours keep the inks’ pitch', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const lefts = async () =>
      page
        .locator('.pen-editor .swatch')
        .evaluateAll((els) => els.map((el) => el.getBoundingClientRect().left));
    await page.locator('.pen-row').nth(0).click();
    const inks = await lefts();
    await page.locator('.pen-row').nth(1).click();
    const marker = await lefts();
    const step = (inks[1] ?? 0) - (inks[0] ?? 0);
    expect(marker).toHaveLength(5);
    for (let i = 1; i < marker.length; i++) {
      expect(Math.abs((marker[i] ?? 0) - (marker[i - 1] ?? 0) - step)).toBeLessThanOrEqual(0.5);
    }
    expect(Math.abs((marker[0] ?? 0) - (inks[0] ?? 0))).toBeLessThanOrEqual(0.5);
  });
});

/** Makes the core refuse the next `prefs.set` calls, `times` of them, as a full disk does. */
async function refusePrefs(page: Page, times = 1) {
  await page.evaluate((times) => {
    const mock = (
      globalThis as unknown as {
        paigaresMock: { call: (name: string, args: unknown) => Promise<unknown> };
      }
    ).paigaresMock;
    const call = mock.call.bind(mock);
    let left = times;
    mock.call = (name, args) =>
      name === 'prefs.set' && left-- > 0
        ? new Promise((_, reject) => setTimeout(() => reject(new Error('disk full')), 50))
        : call(name, args);
  }, times);
}

// Design round of 23 December 2026: after a refused `prefs.set` the control kept the refused
// choice while the app went on with the stored one.
test.describe('Einstellungen, a refused change', () => {
  test.use({ locale: 'de-DE' });

  const REFUSED = 'Die Einstellung ließ sich nicht speichern. Versuche es erneut.';

  test('a segmented control goes back to its stored value', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const left = page.getByRole('radio', { name: 'Links' });
    const right = page.getByRole('radio', { name: 'Rechts' });
    await expect(right).toBeChecked();
    await refusePrefs(page);
    await left.click();
    await expect(page.getByRole('alert')).toHaveText(REFUSED);
    await expect(right).toBeChecked();
    await expect(left).not.toBeChecked();
    // The same choice again goes through: the control did not think it was already made.
    await left.click();
    await expect(left).toBeChecked();
    await expect(page.getByRole('alert')).toHaveCount(0);
  });

  test('a switch, a theme and the language go back', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const taps = page.getByRole('switch', { name: /^Mit zwei Fingern tippen/ });
    // Off until the person switches it on: a palm can look like the tap (UX-2FTAP).
    await expect(taps).not.toBeChecked();
    await refusePrefs(page, 3);
    await taps.click();
    await expect(page.getByRole('alert')).toHaveText(REFUSED);
    await expect(taps).not.toBeChecked();

    const theme = page.getByLabel('Helles Thema');
    const before = await theme.inputValue();
    await theme.selectOption({ index: 3 });
    await expect(page.getByRole('alert')).toHaveText(REFUSED);
    await expect(theme).toHaveValue(before);

    await page.getByRole('radio', { name: 'English' }).click();
    await expect(page.getByRole('alert')).toHaveText(REFUSED);
    await expect(
      page.getByRole('group', { name: 'Sprache' }).getByRole('radio', { name: 'System' }),
    ).toBeChecked();
    await expect(page.locator('html')).toHaveAttribute('lang', 'de');
  });

  test('the Stift’s kind, colour and width go back', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await page.locator('.pen-row').first().click();
    const editor = page.locator('.pen-editor');
    const slider = editor.getByRole('slider');
    const width = await slider.inputValue();
    await refusePrefs(page, 3);

    await editor.getByRole('radio', { name: 'Bleistift' }).click();
    await expect(page.getByRole('alert')).toHaveText(REFUSED);
    await expect(editor.getByRole('radio', { name: 'Füller' })).toBeChecked();

    await editor.getByRole('radio', { name: 'Rot' }).click();
    await expect(page.getByRole('alert')).toHaveText(REFUSED);
    await expect(editor.getByRole('radio', { name: 'Tinte' })).toBeChecked();
    await expect(editor.locator('.colour legend .value')).toHaveText('Tinte');

    await slider.focus();
    await page.keyboard.press('ArrowRight');
    await expect(page.getByRole('alert')).toHaveText(REFUSED);
    await expect(slider).toHaveValue(width);
  });
});

// Code review of 23 December 2026: with a core that takes 120 ms the new Stiftart was lost.
test.describe('Einstellungen, two quick changes', () => {
  test.use({ locale: 'de-DE' });

  test('Stiftart and then Farbe keeps both', async ({ page }) => {
    await page.goto('/?mock=demo&latency=120#/settings');
    const row = page.locator('.pen-row').first();
    await row.click();
    const editor = page.locator('.pen-editor');
    // Both presses in the page, 40 ms apart: a click from here comes after the first is saved.
    await editor.evaluate(async (el) => {
      const press = (name: string) =>
        [...el.querySelectorAll('label')]
          .find((l) => l.textContent?.trim() === name || l.querySelector(`[aria-label="${name}"]`))
          ?.click();
      press('Bleistift');
      await new Promise((resolve) => setTimeout(resolve, 40));
      press('Rot');
    });
    await page.waitForTimeout(500);
    await expect(editor.getByRole('radio', { name: 'Bleistift' })).toBeChecked();
    await expect(editor.getByRole('radio', { name: 'Rot' })).toBeChecked();
    await row.click();
    await expect(row.locator('.pen-meta')).toHaveText('Bleistift, Rot');
  });
});

// Plan, 19 December 2026: "Handschrift lesen" decides who reads (docs/api/test3.md §5).
test.describe('Einstellungen, Handschrift lesen', () => {
  test.use({ locale: 'de-DE' });

  const group = (page: Page) => page.getByRole('group', { name: 'Handschrift lesen' });
  const line = (page: Page) => page.locator('.reader');

  test('offers Automatisch, Dieses Gerät and Aus, and says who reads', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await expect(group(page).getByRole('radio')).toHaveCount(3);
    await expect(group(page).getByRole('radio', { name: 'Automatisch' })).toBeChecked();
    await expect(line(page)).toHaveText('Dieses Gerät liest deine Handschrift.');
    await group(page).getByRole('radio', { name: 'Aus' }).click();
    // The core says so itself (`reader_changed`).
    await expect(line(page)).toHaveText('Deine Handschrift wird nicht gelesen.');
    await group(page).getByRole('radio', { name: 'Dieses Gerät' }).click();
    await expect(line(page)).toHaveText('Dieses Gerät liest deine Handschrift.');
    await page.reload();
    await expect(line(page)).toBeVisible();
  });

  test('says that the model is missing', async ({ page }) => {
    await page.goto('/?mock=no-model#/settings');
    await expect(line(page)).toHaveText('Zum Lesen fehlt noch das Modell (1,6 GB).');
  });

  // Issue 122: both read "Deine Handschrift wird nicht gelesen.", the line of "Aus".
  test('says that the program that reads is missing, and asks again in the window', async ({
    page,
  }) => {
    await page.goto('/?mock=no-runtime#/settings');
    await expect(line(page)).toHaveText(
      'Zum Lesen deiner Handschrift fehlt das Programm llama-server. Installiere es im PATH, dann ' +
        'findet Paigares es von selbst. Oder starte Paigares mit PAIGARES_LLAMA_SERVER und dem ' +
        'Pfad dazu.',
    );
    // What one types stands apart from the prose, each name in one piece.
    const names = line(page).locator('code');
    await expect(names).toHaveText(['llama-server', 'PAIGARES_LLAMA_SERVER']);
    for (const name of await names.all()) {
      expect(await name.evaluate((el) => el.getClientRects().length)).toBe(1);
    }
    await group(page).getByRole('radio', { name: 'Aus' }).click();
    await expect(line(page)).toHaveText('Deine Handschrift wird nicht gelesen.');
    await group(page).getByRole('radio', { name: 'Automatisch' }).click();
    await expect(line(page)).toContainText('fehlt das Programm llama-server.');
    // Installed in a terminal: back in the window, the line asks the core, which looks again.
    await page.evaluate((mock) => {
      type Call = (op: string, args: object) => Promise<unknown>;
      const api = (globalThis as unknown as Record<string, { call: Call }>)[mock];
      if (!api) throw new Error('no mock');
      const call = api.call.bind(api);
      const ready = { state: 'ready', model: 'qwen3-vl-2b-q4', server: false };
      api.call = (op, args) => (op === 'reader.status' ? Promise.resolve(ready) : call(op, args));
      window.dispatchEvent(new Event('focus'));
    }, mockOf);
    await expect(line(page)).toHaveText('Dieses Gerät liest deine Handschrift.');
  });

  test('says that the program that reads keeps failing, and how, and tries again', async ({
    page,
  }) => {
    await page.goto('/?mock=reader-failing#/settings');
    await expect(line(page)).toHaveText(
      'Deine Handschrift wird nicht gelesen: Das Programm llama-server endet mit Code 127. Prüfe ' +
        'es oder installiere es neu.',
    );
    const again = page.locator('.reader-row').getByRole('button', { name: 'Erneut versuchen' });
    // The strong border had 2.7:1 on the warning fill (beauty round of 24 December 2026).
    const edges = await edgeInThemes(page, again, page.locator('.reader-row'));
    expect(Object.keys(edges)).toHaveLength(19);
    for (const [theme, ratio] of Object.entries(edges)) {
      expect(ratio, theme).toBeGreaterThanOrEqual(3);
    }
    await again.press('Enter');
    await expect(line(page)).toHaveText('Dieses Gerät liest deine Handschrift.');
    await expect(again).toHaveCount(0);
    // The button is gone; the keyboard stays at the choice it belongs to.
    await expect(page.locator('#reading')).toBeFocused();
  });

  test.describe('on Android', () => {
    test.use({ userAgent: ANDROID });

    for (const scenario of ['no-model', 'no-runtime', 'reader-failing']) {
      test(`says that the ink is not read here, and asks for nothing (${scenario})`, async ({
        page,
      }) => {
        await page.goto(`/?mock=${scenario}#/settings`);
        await expect(line(page)).toHaveText(
          'Deine Handschrift wird auf diesem Gerät nicht gelesen. Die Tinte bleibt, wie sie ist.',
        );
        await expect(page.locator('[data-action="reader.retry"]')).toHaveCount(0);
      });
    }
  });

  test('can take the focus when another screen leads to it', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    const reading = page.locator('#reading');
    await expect(reading).toBeVisible();
    await reading.evaluate((el: HTMLElement) => el.focus());
    await expect(reading).toBeFocused();
    await expect(reading).toBeInViewport();
  });
});
