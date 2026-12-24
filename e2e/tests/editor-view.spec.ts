// Where the page sits in the editor, and what a highlighter's dot in the bar shows (rework of
// 13 December 2026, after the beauty round's findings). Each test failed before its fix: from
// about 700 px on the page sat at x = 2 with a strip of desk of 30 px on its right, the page
// indicator hung over the page's edge, and the dark themes drew the Marker's dot in the olive
// of its band.

import { expect, test, type Page } from '@playwright/test';
import { editorReady, newCourse } from './editor-probe';

interface Box {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** The first page's sheet and the stage around it, in CSS px of the window. */
async function placement(page: Page): Promise<{ stage: Box; sheet: Box }> {
  return page.evaluate(() => {
    const box = (el: Element) => {
      const r = el.getBoundingClientRect();
      return { left: r.left, right: r.right, top: r.top, bottom: r.bottom };
    };
    const stage = document.querySelector('.stage') as HTMLElement;
    // The engine's stage holds one sheet per page, the first page first in the column.
    const sheets = [...stage.querySelectorAll('[data-sheet]')].map(box);
    const sheet = sheets.reduce((a, b) => (b.top < a.top ? b : a));
    return { stage: box(stage), sheet };
  });
}

/** The desk left and right of the page. */
async function gutters(page: Page): Promise<{ left: number; right: number }> {
  const { stage, sheet } = await placement(page);
  return { left: sheet.left - stage.left, right: stage.right - sheet.right };
}

const SIZES = [
  { width: 360, height: 800 },
  { width: 412, height: 915 },
  { width: 800, height: 1280 },
  { width: 1280, height: 800 },
  { width: 1366, height: 912 },
  { width: 1920, height: 1080 },
];

test.use({ locale: 'de-DE' });

for (const size of SIZES) {
  const name = `${size.width}x${size.height}`;

  test(`the page has the same desk on both sides at ${name}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await newCourse(page);

    // Fitted to the width: a small margin, the same left and right (within a device pixel).
    const fitted = await gutters(page);
    info.annotations.push({
      type: 'gutters',
      description: `${name} fitted: left ${fitted.left.toFixed(1)}, right ${fitted.right.toFixed(1)} px`,
    });
    expect(Math.abs(fitted.left - fitted.right)).toBeLessThanOrEqual(1);
    expect(fitted.left).toBeGreaterThanOrEqual(15);
    expect(fitted.left).toBeLessThanOrEqual(17);

    // Zoomed out the page is narrower than the window: still centred.
    await page.locator('.stage').hover();
    for (let step = 0; step < 2; step++) {
      await page.keyboard.down('Control');
      await page.mouse.wheel(0, 120);
      await page.keyboard.up('Control');
    }
    await expect.poll(async () => (await gutters(page)).left).toBeGreaterThan(fitted.left + 20);
    const small = await gutters(page);
    info.annotations.push({
      type: 'gutters',
      description: `${name} zoomed out: left ${small.left.toFixed(1)}, right ${small.right.toFixed(1)} px`,
    });
    expect(Math.abs(small.left - small.right)).toBeLessThanOrEqual(1);
  });
}

for (const size of [SIZES[1], SIZES[3], SIZES[5]] as typeof SIZES) {
  const name = `${size.width}x${size.height}`;

  test(`the page indicator stays inside the page's edges at ${name}`, async ({
    page,
    browserName,
  }) => {
    // Playwright's WebKit did not show the indicator after six zoom steps by Control and the wheel
    // at 1920x1080 on the CI runner (14 December 2026); zoom by the menu and the keys is covered
    // elsewhere, and the R1 checklist looks at the indicator in WebKitGTK.
    test.fixme(
      browserName === 'webkit' && size.width === 1920,
      'WebKit: Control and wheel zoom at 1920x1080',
    );
    await page.setViewportSize(size);
    await newCourse(page);
    await page.locator('.stage').hover();
    // The indicator goes 800 ms after the last scroll, sooner than a slow runner gets from one
    // question to the next. `show` brings it back for every try, and one call reads its box.
    const shown = async (show: () => Promise<void>, check: (chip: Box) => Promise<void>) => {
      await expect(async () => {
        await show();
        const chip = await page.waitForFunction(
          () => {
            const r = document.querySelector('.indicator')?.getBoundingClientRect();
            return r ? { left: r.left, right: r.right, top: r.top, bottom: r.bottom } : null;
          },
          undefined,
          { timeout: 1000 },
        );
        await check((await chip.jsonValue()) as Box);
      }).toPass({ timeout: 15_000 });
    };
    const zoom = async (by: number) => {
      await page.keyboard.down('Control');
      await page.mouse.wheel(0, by);
      await page.keyboard.up('Control');
    };
    /** Down and up again, so that every try moves the page. */
    const nudge = (by: number) => {
      let next = by;
      return async () => {
        await page.mouse.wheel(0, next);
        next = -next;
      };
    };

    // At the very top of the lecture, where the desk above the first page shows: scrolling up
    // against the top changes nothing, so zoom out a step to make the indicator show there.
    await shown(
      () => zoom(60),
      async (chip) => {
        const { sheet } = await placement(page);
        expect(chip.left - sheet.left).toBeGreaterThanOrEqual(8);
        expect(sheet.right - chip.right).toBeGreaterThanOrEqual(8);
        expect(chip.top - sheet.top).toBeGreaterThanOrEqual(8);
      },
    );

    // Fitted to the width again and scrolled into the page.
    await page.keyboard.press('Control+0');
    await shown(nudge(300), async (chip) => {
      const { sheet } = await placement(page);
      expect(chip.left - sheet.left).toBeGreaterThanOrEqual(8);
      expect(sheet.right - chip.right).toBeGreaterThanOrEqual(8);
    });

    // Zoomed in the page is wider than the window: the indicator keeps to the window's edge.
    for (let step = 0; step < 6; step++) await zoom(-120);
    await shown(nudge(120), async (chip) => {
      const { sheet } = await placement(page);
      expect(sheet.right).toBeGreaterThan(size.width);
      expect(size.width - chip.right).toBeGreaterThanOrEqual(8);
      expect(size.width - chip.right).toBeLessThanOrEqual(16);
    });
  });
}

for (const scheme of ['light', 'dark'] as const) {
  test(`the Textmarker's dot in the bar shows the bright base colour on ${scheme}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.emulateMedia({ colorScheme: scheme });
    await newCourse(page);
    await editorReady(page);

    // The Textmarker of a fresh installation is yellow.
    const dot = page.locator('[data-action="pen.marker"] .dot');
    await expect(dot).toHaveClass(/band/);
    const seen = await dot.evaluate((el) => {
      const resolve = (value: string) => {
        const probe = document.createElement('span');
        probe.style.background = value;
        document.body.append(probe);
        const colour = getComputedStyle(probe).backgroundColor;
        probe.remove();
        return colour;
      };
      const style = getComputedStyle(el);
      return {
        dot: style.backgroundColor,
        swatch: resolve('var(--hl-yellow-swatch)'),
        band: resolve('var(--hl-yellow)'),
        // The ring that keeps the dot apart from the bar stays.
        ring: `${style.outlineStyle} ${style.outlineWidth}`,
        inline: (el as HTMLElement).style.background,
      };
    });
    expect(seen.swatch).toBe('rgb(255, 216, 61)');
    expect(seen.dot).toBe(seen.swatch);
    expect(seen.ring).toBe('solid 1px');
    // A theme without the swatch token falls back to the band.
    expect(seen.inline).toContain('var(--hl-yellow-swatch, var(--hl-yellow))');
    if (scheme === 'dark') expect(seen.band).not.toBe(seen.swatch);

    // The Stift's dot is its ink.
    const ink = await page.locator('[data-action="pen.main"] .dot').evaluate((el) => ({
      inline: (el as HTMLElement).style.background,
      band: el.classList.contains('band'),
    }));
    expect(ink).toEqual({ inline: 'var(--ink-ink)', band: false });
  });
}

// Audit of 23 December 2026: with the keyboard alone nothing scrolled the page.
test('the page keys and the arrows scroll the page, and a menu keeps them', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await newCourse(page);
  const top = async () => (await placement(page)).sheet.top;
  const start = await top();
  await page.keyboard.press('PageDown');
  await expect.poll(top).toBeLessThan(start - 500);
  const down = await top();
  await page.keyboard.press('ArrowDown');
  await expect.poll(top).toBeLessThan(down - 40);
  await page.keyboard.press('ArrowUp');
  await expect.poll(top).toBeCloseTo(down, 0);
  // From a button of the bar too: focus stays there after a click.
  await page.locator('[data-action="tool.eraser"]').click();
  await page.keyboard.press('PageUp');
  await expect.poll(top).toBeCloseTo(start, 0);
  await page.locator('[data-action="more.open"]').click();
  await page.keyboard.press('PageDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Escape');
  expect(await top()).toBeCloseTo(start, 0);
});
