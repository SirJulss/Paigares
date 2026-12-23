// Bar round of 20 December 2026, polish loop 1 (docs/reviews/editor/2026-12-20/polish-1.md). Each
// test failed before its fix: nothing showed that a second press on the active Stift opens its
// options, the active tool stood out from a light bar by about 1.2:1 and the slider's empty track
// by 2.1:1, the selection toolbar covered the bar's edge at 800x1280, a phone's popover was
// narrower than the page and sat on the bottom bar, the chosen swatch's ring stood outside the
// labels' edge, ⋮ drew a hairline under every entry and kept the trash entries apart, and the
// colour had no name next to Farbe.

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

/** WCAG contrast of two computed `rgb(…)` colours. */
function contrast(a: string, b: string): number {
  const lum = (css: string) => {
    const [r, g, bl] = (css.match(/[\d.]+/g) ?? []).slice(0, 3).map((v) => Number(v) / 255);
    const lin = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    return 0.2126 * lin(r ?? 0) + 0.7152 * lin(g ?? 0) + 0.0722 * lin(bl ?? 0);
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
}

/** Draws a lasso around the demo ink at the top of the first page. */
async function lassoTop(page: Page) {
  const box = await boxOf(page.locator('.stage'));
  const at = (fx: number, fy: number) => [box.x + fx * box.width, box.y + fy * box.width] as const;
  const start = at(0.06, 0.08);
  await page.mouse.move(...start);
  await page.mouse.down();
  for (const p of [at(0.62, 0.08), at(0.62, 0.4), at(0.06, 0.4), start]) {
    await page.mouse.move(...p, { steps: 6 });
  }
  await page.mouse.up();
  return start[1];
}

test.describe('800x1280', () => {
  test.use({ viewport: { width: 800, height: 1280 } });

  test('the active Stift, Textmarker and Radierer show a caret, the others none', async ({
    page,
  }) => {
    await openLecture(page);
    const stift = page.locator('.bar [data-action="pen.main"]');
    const marker = page.locator('.bar [data-action="pen.marker"]');
    await expect(stift.locator('.caret')).toBeVisible();
    await expect(marker.locator('.caret')).toHaveCount(0);
    await marker.click();
    await expect(marker.locator('.caret')).toBeVisible();
    await expect(stift.locator('.caret')).toHaveCount(0);
    // Bar round 2 of 20 December 2026: the Radierer has options too, and says so the same way.
    await page.keyboard.press('e');
    await expect(page.locator('.bar .caret')).toHaveCount(1);
    await expect(page.locator('.bar [data-action="tool.eraser"] .caret')).toBeVisible();
    await page.keyboard.press('l');
    await expect(page.locator('.bar .caret')).toHaveCount(0);
    // Taking a tool moves nothing in the bar.
    const before = await boxOf(page.locator('.bar [data-action="tool.eraser"]'));
    await page.keyboard.press('1');
    expect(await boxOf(page.locator('.bar [data-action="tool.eraser"]'))).toEqual(before);
  });

  test('the active tool stands out from a light bar by at least 3:1', async ({ page }) => {
    await openLecture(page);
    const colours = await page.evaluate(() => {
      const bar = document.querySelector('.bar[role="toolbar"]');
      const stift = document.querySelector('.bar [data-action="pen.main"]');
      if (!bar || !stift) throw new Error('no bar');
      return {
        bar: getComputedStyle(bar).backgroundColor,
        ring: getComputedStyle(stift).boxShadow,
      };
    });
    const ring = /rgba?\([^)]*\)/.exec(colours.ring)?.[0] ?? '';
    expect(ring).not.toBe('');
    expect(contrast(ring, colours.bar)).toBeGreaterThanOrEqual(3);
  });

  test('the selection toolbar stays 8 px below the bar, under a selection near the top', async ({
    page,
  }) => {
    await openLecture(page);
    await page.keyboard.press('l');
    const lassoTopY = await lassoTop(page);
    const toolbar = await boxOf(page.locator('.selection[role="toolbar"]'));
    const bar = await boxOf(page.getByRole('toolbar', { name: 'Werkzeuge' }));
    expect(toolbar.y).toBeGreaterThanOrEqual(bar.y + bar.height + 8 - 0.5);
    // No room above the selection under the bar: the toolbar takes its lower side.
    expect(toolbar.y).toBeGreaterThan(lassoTopY);
  });

  test('the slider’s empty track keeps 3:1 on the popover', async ({ page }) => {
    await openLecture(page);
    await page.locator('.bar [data-action="pen.main"]').click();
    const colours = await page.getByRole('dialog').evaluate((dialog) => {
      const slider = dialog.querySelector('.slider');
      if (!slider) throw new Error('no slider');
      return {
        track: getComputedStyle(slider, '::before').backgroundColor,
        surface: getComputedStyle(dialog).backgroundColor,
      };
    });
    expect(contrast(colours.track, colours.surface)).toBeGreaterThanOrEqual(3);
  });
});

test.describe('phone, 412x915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true });

  test('the Stift popover shares the page’s margins and keeps 8 px above the bar', async ({
    page,
  }) => {
    await openLecture(page);
    await page.locator('.bar [data-action="pen.main"]').click();
    const dialog = await boxOf(page.getByRole('dialog', { name: 'Stift anpassen' }));
    const bar = await boxOf(page.getByRole('toolbar', { name: 'Werkzeuge' }));
    expect(Math.abs(dialog.x - 16)).toBeLessThanOrEqual(0.5);
    expect(Math.abs(412 - (dialog.x + dialog.width) - 16)).toBeLessThanOrEqual(0.5);
    expect(bar.y - (dialog.y + dialog.height)).toBeGreaterThanOrEqual(8 - 0.5);
    // The seven inks stay one row of full targets.
    const swatches = page.getByRole('dialog').locator('.swatch');
    const tops = await swatches.evaluateAll((els) => els.map((el) => el.getBoundingClientRect()));
    expect(new Set(tops.map((r) => Math.round(r.top))).size).toBe(1);
    for (const r of tops) expect(r.width).toBeGreaterThanOrEqual(48);
  });

  test('⋮ runs from the button upward: the Lasso next to it, the trash entries at the top', async ({
    page,
  }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    const order = await menu
      .locator('[data-action], [role="separator"]')
      .evaluateAll((els) => els.map((el) => el.getAttribute('data-action') ?? '|'));
    expect(order.slice(0, 3)).toEqual(['lecture.trash', 'page.trash', '|']);
    expect(order.filter((id) => id === '|')).toHaveLength(1);
    expect(order.at(-1)).toBe('tool.lasso');
    const box = await boxOf(menu);
    const bar = await boxOf(page.getByRole('toolbar', { name: 'Werkzeuge' }));
    expect(bar.y - (box.y + box.height)).toBeGreaterThanOrEqual(8 - 0.5);
    expect(412 - (box.x + box.width)).toBeGreaterThanOrEqual(16 - 0.5);
  });
});

test.describe('1280x800 with a mouse', () => {
  test.use({ viewport: { width: 1280, height: 800 } });

  test('the inks span the column and the chosen ring ends on the labels’ edge', async ({
    page,
  }) => {
    await openLecture(page);
    await page.locator('.bar [data-action="pen.main"]').click();
    const dialog = page.getByRole('dialog');
    const edges = await dialog.evaluate((el) => {
      const label = el.querySelector('.colour legend')?.getBoundingClientRect();
      const kinds = el.querySelector('.kinds')?.getBoundingClientRect();
      const dots = [...el.querySelectorAll('.swatch .dot')].map((d) => d.getBoundingClientRect());
      return {
        start: label?.left ?? 0,
        end: kinds?.right ?? 0,
        first: dots[0]?.left ?? 0,
        last: dots.at(-1)?.right ?? 0,
      };
    });
    // The checked ring: 4 px of surface and the 2 px ring outside the dot.
    expect(edges.first - 6).toBeGreaterThanOrEqual(edges.start - 0.5);
    expect(edges.last + 6).toBeLessThanOrEqual(edges.end + 0.5);
    expect(edges.last + 6).toBeGreaterThanOrEqual(edges.end - 0.5);
  });

  test('Farbe names the chosen colour, as Breite shows its width', async ({ page }) => {
    await openLecture(page);
    await page.locator('.bar [data-action="pen.main"]').click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.locator('.colour legend .value')).toHaveText('Tinte');
    await dialog.getByRole('radio', { name: 'Rot' }).check({ force: true });
    await expect(dialog.locator('.colour legend .value')).toHaveText('Rot');
    // Stiftart shows names only, as in Einstellungen.
    await expect(dialog.locator('.kind svg')).toHaveCount(0);
  });

  test('the zoom row reads −, the percentage, + and Seitenbreite, without frames', async ({
    page,
  }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    // Round of 23 December 2026: they had the menu's only frames.
    for (const id of ['zoom.out', 'zoom.in', 'zoom.fit']) {
      const item = menu.locator(`[data-action="${id}"]`);
      expect(await item.evaluate((el) => getComputedStyle(el).borderTopWidth), id).toBe('0px');
    }
    const out = await boxOf(menu.locator('[data-action="zoom.out"]'));
    const value = await boxOf(menu.locator('.row .value'));
    const zoomIn = await boxOf(menu.locator('[data-action="zoom.in"]'));
    const fit = await boxOf(menu.locator('[data-action="zoom.fit"]'));
    // The percentage stands between its two buttons, so Seitenbreite does not read as its name.
    expect(value.x).toBeGreaterThanOrEqual(out.x + out.width - 0.5);
    expect(zoomIn.x).toBeGreaterThanOrEqual(value.x + value.width - 0.5);
    expect(fit.x - (zoomIn.x + zoomIn.width)).toBeGreaterThanOrEqual(8 - 0.5);
  });
});
