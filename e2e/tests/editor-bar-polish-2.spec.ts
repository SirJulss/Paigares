// Bar round of 20 December 2026, polish loop 2 (docs/reviews/editor/2026-12-20/polish-2.md). Each
// test failed before its fix: a new lecture opened on a patchwork of paper grid drawn at two
// scales, the active Radierer showed no caret and opened a narrow card on a phone, the ink dot sat
// on the Stift's and Textmarker's glyphs, the zoom buttons in ⋮ were 32 px frames beside a label
// that read as the row's name, Strg+0 stood apart from the shortcut column, popovers and the
// selection toolbar had a dark edge fainter than the paper's grid, Auf Seite verschieben… had an
// icon nobody read, and the highlighter colours stood further apart than the inks.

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
}

/** The left edges of a popover's swatches from the popover's edge, in order. */
async function swatchLefts(dialog: Locator): Promise<number[]> {
  return dialog.evaluate((el) => {
    const x = el.getBoundingClientRect().left;
    return [...el.querySelectorAll('.swatch')].map((s) => s.getBoundingClientRect().left - x);
  });
}

test.describe('R1, 1920x1080 with touch', () => {
  test.use({ viewport: { width: 1920, height: 1080 }, hasTouch: true });

  // The first screen of a new lecture: the layout painted tiles at the engine's first zoom before
  // the page was fitted, and the fitted tiles replaced them one by one, so sharp and stretched
  // tiles stood side by side. Now the tiles of one zoom show at a time.
  test('a new lecture’s grid shows tiles of one scale only, from the first frame', async ({
    page,
  }) => {
    await page.goto('/?mock=demo');
    await page.locator('.screen-row').first().click();
    await page.evaluate(() => {
      const w = window as unknown as { tileScales: number[] };
      w.tileScales = [];
      const look = () => {
        const shown = [...document.querySelectorAll<HTMLCanvasElement>('[data-tiles] > canvas')]
          .filter((c) => c.style.visibility !== 'hidden')
          .map((c) => c.style.width);
        w.tileScales.push(new Set(shown).size);
        if (document.querySelector('[data-tiles="ready"]') === null) requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    });
    await page.locator('[data-action="lecture.start"]').first().click();
    await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');
    const scales = await page.evaluate(
      () => (window as unknown as { tileScales: number[] }).tileScales,
    );
    expect(Math.max(...scales)).toBeLessThanOrEqual(1);
  });
});

test.describe('800x1280', () => {
  test.use({ viewport: { width: 800, height: 1280 } });

  test('the ink dot sits beside the Stift’s and Textmarker’s glyphs, not on them', async ({
    page,
  }) => {
    await openLecture(page);
    for (const id of ['pen.main', 'pen.marker']) {
      const button = page.locator(`.bar [data-action="${id}"]`);
      const glyph = await boxOf(button.locator('.preset svg'));
      const dot = await boxOf(button.locator('.dot'));
      const apart = dot.x >= glyph.x + glyph.width || dot.y >= glyph.y + glyph.height;
      expect(apart, id).toBe(true);
      expect(dot.width).toBeLessThanOrEqual(8);
      // Inside its button, clear of the caret above it.
      const own = await boxOf(button);
      expect(dot.x + dot.width).toBeLessThanOrEqual(own.x + own.width);
      expect(dot.y + dot.height).toBeLessThanOrEqual(own.y + own.height);
    }
    const caret = await boxOf(page.locator('.bar [data-action="pen.main"] .caret svg'));
    const dot = await boxOf(page.locator('.bar [data-action="pen.main"] .dot'));
    expect(dot.y).toBeGreaterThanOrEqual(caret.y + caret.height);
  });

  test('the highlighter colours keep the inks’ pitch from the same edge', async ({ page }) => {
    await openLecture(page);
    await page.locator('.bar [data-action="pen.main"]').click();
    const inks = await swatchLefts(page.getByRole('dialog'));
    await page.keyboard.press('Escape');
    await page.locator('.bar [data-action="pen.marker"]').click();
    await page.locator('.bar [data-action="pen.marker"]').click();
    const marker = await swatchLefts(page.getByRole('dialog'));
    expect(inks).toHaveLength(7);
    expect(marker).toHaveLength(5);
    const pitch = (xs: number[]) => xs.slice(1).map((x, i) => x - (xs[i] ?? 0));
    for (const step of [...pitch(inks), ...pitch(marker)]) {
      expect(Math.abs(step - (pitch(inks)[0] ?? 0))).toBeLessThanOrEqual(0.5);
    }
    expect(Math.abs((marker[0] ?? 0) - (inks[0] ?? 0))).toBeLessThanOrEqual(0.5);
  });

  test('the selection’s Auf Seite verschieben… is a page with an arrow into it', async ({
    page,
  }) => {
    await openLecture(page);
    await page.keyboard.press('l');
    await lassoTop(page);
    const move = page.locator('.selection [data-action="sel.move"]');
    await expect(move).toBeVisible();
    // The sprite's shape of `file-symlink`: the arrow's chevron into the page.
    await expect(move.locator('svg path[d="m10 18 3-3-3-3"]')).toHaveCount(1);
  });
});

test.describe('phone, 412x915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true });

  test('the Radierer’s popover is the same full-width sheet as the Stift’s', async ({ page }) => {
    await openLecture(page);
    const eraser = page.locator('.bar [data-action="tool.eraser"]');
    await eraser.click();
    await expect(eraser.locator('.caret')).toBeVisible();
    await eraser.click();
    const sheet = await boxOf(page.getByRole('dialog', { name: 'Radierer anpassen' }));
    await page.keyboard.press('Escape');
    await page.locator('.bar [data-action="pen.main"]').click();
    await page.locator('.bar [data-action="pen.main"]').click();
    const pen = await boxOf(page.getByRole('dialog', { name: 'Stift anpassen' }));
    expect(Math.abs(sheet.x - pen.x)).toBeLessThanOrEqual(0.5);
    expect(Math.abs(sheet.width - pen.width)).toBeLessThanOrEqual(0.5);
    expect(Math.abs(sheet.y + sheet.height - (pen.y + pen.height))).toBeLessThanOrEqual(0.5);
  });

  test('the zoom buttons and Seitenbreite in ⋮ are full touch targets', async ({ page }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    for (const id of ['zoom.out', 'zoom.fit', 'zoom.in']) {
      const box = await boxOf(page.getByRole('menu').locator(`[data-action="${id}"]`));
      expect(box.width, id).toBeGreaterThanOrEqual(48 - 0.5);
      expect(box.height, id).toBeGreaterThanOrEqual(48 - 0.5);
    }
  });

  test('a long press on Auf Seite verschieben… shows its name and moves nothing', async ({
    page,
  }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menu').locator('[data-action="tool.lasso"]').click();
    await lassoTop(page);
    const move = page.locator('.selection [data-action="sel.move"]');
    const tip = page.locator('.selection .wrap:has([data-action="sel.move"]) .tooltip');
    await expect(tip).toBeHidden();
    const touch = { pointerType: 'touch', isPrimary: true, bubbles: true, pointerId: 9 };
    await move.dispatchEvent('pointerdown', touch);
    await page.waitForTimeout(700);
    await expect(tip).toBeVisible();
    await expect(tip).toHaveText('Auf Seite verschieben…');
    const box = await boxOf(tip);
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(412);
    await move.dispatchEvent('pointerup', touch);
    await move.dispatchEvent('click');
    await expect(tip).toBeHidden();
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });
});

test.describe('1280x800 with a mouse', () => {
  test.use({ viewport: { width: 1280, height: 800 } });

  test('the zoom row has 40 px targets and the shortcuts end on one edge', async ({ page }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    for (const id of ['zoom.out', 'zoom.fit', 'zoom.in']) {
      const box = await boxOf(menu.locator(`[data-action="${id}"]`));
      expect(box.width, id).toBeGreaterThanOrEqual(40 - 0.5);
      expect(box.height, id).toBeGreaterThanOrEqual(40 - 0.5);
    }
    const rights = await menu
      .locator('.kbd')
      .evaluateAll((els) =>
        els.filter((el) => el.checkVisibility()).map((el) => el.getBoundingClientRect().right),
      );
    expect(rights.length).toBeGreaterThanOrEqual(2);
    for (const r of rights) expect(Math.abs(r - (rights[0] ?? 0))).toBeLessThanOrEqual(0.5);
    // Seitenbreite still teaches its shortcut, in its tooltip as the zoom buttons do.
    await menu.locator('[data-action="zoom.fit"]').hover();
    await expect(menu.locator('[data-action="zoom.fit"] .tip')).toHaveText('Strg+0');
  });
});

test.describe('dark, 800x1280', () => {
  test.use({ viewport: { width: 800, height: 1280 }, colorScheme: 'dark' });

  test('popovers, ⋮ and the selection toolbar stand off the paper by more than its grid', async ({
    page,
  }) => {
    await openLecture(page);
    const paper = await page
      .locator('[data-sheet]')
      .first()
      .evaluate((el) => getComputedStyle(el).backgroundColor);
    const edge = (locator: Locator) =>
      locator.evaluate((el) => getComputedStyle(el).borderTopColor);
    // The grid measured 1.31:1 on the paper, the hairline 1.25:1. The strong border (3:1) was the
    // loudest line on the screen, so what floats has an edge between them (design round of
    // 23 December 2026).
    const quiet = 1.6;
    await page.locator('.bar [data-action="pen.main"]').click();
    expect(contrast(await edge(page.getByRole('dialog')), paper)).toBeGreaterThanOrEqual(quiet);
    await page.keyboard.press('Escape');
    await page.locator('[data-action="more.open"]').click();
    expect(contrast(await edge(page.getByRole('menu')), paper)).toBeGreaterThanOrEqual(quiet);
    await page.keyboard.press('Escape');
    await page.keyboard.press('l');
    await lassoTop(page);
    const bar = page.locator('.selection[role="toolbar"]');
    expect(contrast(await edge(bar), paper)).toBeGreaterThanOrEqual(quiet);
  });
});

test.describe('light, 800x1280', () => {
  test.use({ viewport: { width: 800, height: 1280 }, colorScheme: 'light' });

  // The shadow and the dark highlight were one invalid list, so neither showed.
  test('a light theme keeps the hairline and shows the soft shadow', async ({ page }) => {
    await openLecture(page);
    await page.locator('.bar [data-action="pen.main"]').click();
    const dialog = page.getByRole('dialog');
    const style = await dialog.evaluate((el) => {
      const s = getComputedStyle(el);
      const probe = document.createElement('span');
      probe.style.color = 'var(--border)';
      el.append(probe);
      const border = getComputedStyle(probe).color;
      probe.remove();
      return { edge: s.borderTopColor, border, shadow: s.boxShadow };
    });
    expect(style.edge).toBe(style.border);
    expect(style.shadow).not.toBe('none');
  });
});

// Rating of 23 December 2026, loop 3: with the mouse at rest on "+", the name of the button hung
// over the page from the press until the end of the import.
test('a press puts the tooltip away until the pointer comes back', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await openLecture(page);
  for (const id of ['insert.sheet', 'tool.lasso']) {
    const button = page.locator(`.bar [data-action="${id}"]`);
    const tip = page.locator(`.bar .wrap:has([data-action="${id}"]) .tooltip`);
    await button.hover();
    await expect(tip).toBeVisible();
    await button.click();
    await expect(tip).toBeHidden();
    await page.mouse.move(640, 500);
    await button.hover();
    await expect(tip).toBeVisible();
  }
});
