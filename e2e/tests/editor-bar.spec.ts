// The editor bar of 19 December 2026 (docs/screens/editor.md, owner decision 1): one Stift and
// one Textmarker replace the four saved pens. Acceptance criteria 1, 3, 4, 5 and 10 for the two
// writing tools, against the MockBackend.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import {
  calls,
  core,
  dash,
  editorReady,
  mockOf,
  mutations,
  newCourse,
  path,
  probe,
  saved,
} from './editor-probe';

test.use({ locale: 'de-DE' });

/** Tool and colour byte of every stroke on the lecture's first page, as the core stored them. */
async function storedStyles(page: Page): Promise<{ tool: number; colour: number }[]> {
  const first = (
    await core<{ pages: { id: string }[] }>(page, 'page.list', placeFromUrl(page.url()))
  ).pages[0]?.id;
  if (!first) return [];
  return page.evaluate(
    async ([mockName, id]) => {
      const mock = (globalThis as unknown as Record<string, unknown>)[mockName] as {
        call: (op: string, args: object) => Promise<Uint8Array>;
      };
      const bytes = await mock.call('ink.page', { page: id });
      const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      // Batch header: magic, version, 3 reserved, page, rev, count (docs/api/test1.md §3).
      const count = view.getUint32(32, true);
      const out: { tool: number; colour: number }[] = [];
      let at = 36;
      for (let i = 0; i < count; i++) {
        const flags = bytes[at + 16] ?? 0;
        const len = view.getUint32(at + 20, true);
        const stroke = at + 24;
        // Stroke format v1: byte 2 is the tool, byte 4 the colour.
        out.push({ tool: bytes[stroke + 2] ?? -1, colour: bytes[stroke + 4] ?? -1 });
        at = stroke + len + (flags & 1 ? 24 : 0) + (flags & 2 ? 8 : 0) + (flags & 4 ? 16 : 0);
      }
      return out;
    },
    [mockOf, first] as const,
  );
}

function placeFromUrl(url: string): { course: string; section: string } {
  const match = /\/course\/([0-9A-Z]{26})\/(?:lecture|section)\/([0-9A-Z]{26})/.exec(
    new URL(url).hash,
  );
  if (!match?.[1] || !match[2]) throw new Error(`no lecture in ${url}`);
  return { course: match[1], section: match[2] };
}

/** The accessible names of the bar's controls, in order. */
async function barNames(page: Page): Promise<string[]> {
  return page
    .locator('.bar[role="toolbar"] [data-action]')
    .evaluateAll((els) => els.map((el) => el.getAttribute('data-action') ?? ''));
}

const stift = (page: Page) => page.locator('[data-action="pen.main"]');
const marker = (page: Page) => page.locator('[data-action="pen.marker"]');

test.describe('the bar', () => {
  for (const viewport of [
    { width: 1280, height: 800 },
    { width: 800, height: 1280 },
  ]) {
    test(`reads ‹ Kurs, Stift, Textmarker, Radierer, Lasso, Rückgängig, +, Reinschrift, ⋮ at ${viewport.width}x${viewport.height}`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport);
      await newCourse(page);
      expect(await barNames(page)).toEqual([
        'nav.back',
        'pen.main',
        'pen.marker',
        'tool.eraser',
        'tool.lasso',
        'edit.undo',
        'insert.sheet',
        'view.typeset',
        'more.open',
      ]);
      await expect(stift(page)).toHaveAccessibleName('Stift');
      await expect(marker(page)).toHaveAccessibleName('Textmarker');
      // The tools stand at even gaps of 8 px, the two writing tools first (bar round of
      // 20 December 2026: the gaps were 0, 8 and 0 px).
      const boxes = await Promise.all(
        ['pen.main', 'pen.marker', 'tool.eraser', 'tool.lasso', 'edit.undo'].map(async (id) => {
          const box = await page.locator(`.bar [data-action="${id}"]`).boundingBox();
          if (!box) throw new Error(`no ${id}`);
          return box;
        }),
      );
      const gaps = boxes
        .slice(1)
        .map((b, i) => b.x - ((boxes[i]?.x ?? 0) + (boxes[i]?.width ?? 0)));
      for (const gap of gaps) expect(Math.abs(gap - 8)).toBeLessThanOrEqual(0.5);
      expect(await page.locator('[data-action^="pen."]').count()).toBe(2);
    });
  }

  for (const viewport of [
    { width: 360, height: 800 },
    { width: 412, height: 915 },
  ]) {
    test(`reads ‹, Stift, Textmarker, Radierer, Rückgängig, ⋮ at ${viewport.width}x${viewport.height} without overflow`, async ({
      browser,
      baseURL,
    }) => {
      const page = await browser.newPage({
        baseURL: baseURL ?? '',
        viewport,
        hasTouch: true,
        locale: 'de-DE',
      });
      await newCourse(page);
      expect(await barNames(page)).toEqual([
        'nav.back',
        'pen.main',
        'pen.marker',
        'tool.eraser',
        'edit.undo',
        'more.open',
      ]);
      const overflow = await page
        .locator('.bar[role="toolbar"]')
        .evaluate((el) => el.scrollWidth - el.clientWidth);
      expect(overflow).toBeLessThanOrEqual(0);
      for (const id of ['pen.main', 'pen.marker']) {
        const box = await page.locator(`[data-action="${id}"]`).boundingBox();
        expect(box?.width ?? 0, id).toBeGreaterThanOrEqual(48);
        expect(box?.height ?? 0, id).toBeGreaterThanOrEqual(48);
      }
      await page.close();
    });
  }
});

test.describe('the Stift and the Textmarker', () => {
  test.use({ viewport: { width: 1280, height: 800 } });

  test('tapping the active Stift opens Stiftart in one row, 7 inks and Breite', async ({
    page,
  }) => {
    await newCourse(page);
    await expect(stift(page)).toHaveAttribute('aria-pressed', 'true');
    await stift(page).click();
    const dialog = page.getByRole('dialog', { name: 'Stift anpassen' });
    await expect(dialog).toBeVisible();
    const kinds = dialog.locator('.kind');
    await expect(kinds).toHaveText(['Füller', 'Kugelschreiber', 'Bleistift']);
    const tops = await kinds.evaluateAll((els) =>
      els.map((el) => Math.round(el.getBoundingClientRect().top)),
    );
    expect(new Set(tops).size, 'one row').toBe(1);
    await expect(dialog.getByText('Marker', { exact: true })).toHaveCount(0);
    await expect(dialog.locator('.swatch')).toHaveCount(7);
    await expect(dialog.getByRole('slider', { name: 'Breite' })).toBeVisible();
    const { violations } = await new AxeBuilder({ page })
      .include('[role="dialog"]')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
  });

  test('one tap takes the Textmarker, the next opens its 5 colours and Breite', async ({
    page,
  }) => {
    await newCourse(page);
    await marker(page).click();
    await expect(marker(page)).toHaveAttribute('aria-pressed', 'true');
    await expect(stift(page)).toHaveAttribute('aria-pressed', 'false');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await marker(page).click();
    const dialog = page.getByRole('dialog', { name: 'Textmarker anpassen' });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByText('Stiftart')).toHaveCount(0);
    await expect(dialog.locator('.swatch')).toHaveCount(5);
    await expect(dialog.getByRole('radio', { name: 'Gelb' })).toBeChecked();
    await expect(dialog.getByRole('slider', { name: 'Breite' })).toBeVisible();
    const { violations } = await new AxeBuilder({ page })
      .include('[role="dialog"]')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    // Esc closes it and returns focus.
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
    await expect(marker(page)).toBeFocused();
  });

  // Round of 23 December 2026: the popover does not trap the focus, and once Tab had left it, Esc
  // no longer reached it.
  test('Esc closes the popover also after the focus has left it', async ({ page }) => {
    await newCourse(page);
    await stift(page).click();
    const dialog = page.getByRole('dialog', { name: 'Stift anpassen' });
    await expect(dialog).toBeVisible();
    await expect
      .poll(() => dialog.evaluate((el) => el.contains(document.activeElement)))
      .toBe(true);
    await page.keyboard.press('Shift+Tab');
    await expect
      .poll(() => dialog.evaluate((el) => el.contains(document.activeElement)))
      .toBe(false);
    await expect(dialog).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
    await expect(stift(page)).toBeFocused();
  });

  test('each keeps its own kind, colour and width when the other changes', async ({ page }) => {
    await newCourse(page);
    // The Stift: Kugelschreiber in Blau.
    await stift(page).click();
    let dialog = page.getByRole('dialog', { name: 'Stift anpassen' });
    await dialog.getByRole('radio', { name: 'Kugelschreiber' }).check({ force: true });
    await dialog.getByRole('radio', { name: 'Blau' }).check({ force: true });
    await page.keyboard.press('Escape');
    // The Textmarker: Pink.
    await marker(page).click();
    await marker(page).click();
    dialog = page.getByRole('dialog', { name: 'Textmarker anpassen' });
    await dialog.getByRole('radio', { name: 'Pink' }).check({ force: true });
    await page.keyboard.press('Escape');

    await expect
      .poll(() => core<{ pen: object; highlighter: object }>(page, 'prefs.get'))
      .toMatchObject({
        pen: { kind: 'ballpoint', ink: 'blue', width: 240 },
        highlighter: { colour: 'pink', width: 2400 },
      });
    await expect(stift(page)).toHaveAccessibleDescription(/Kugelschreiber, Blau/);
    await expect(marker(page)).toHaveAccessibleDescription(/Pink/);

    // Back and forth with one tap each; nothing of one reaches the other.
    await stift(page).click();
    await expect(stift(page)).toHaveAttribute('aria-pressed', 'true');
    await marker(page).click();
    await stift(page).click();
    await stift(page).click();
    dialog = page.getByRole('dialog', { name: 'Stift anpassen' });
    await expect(dialog.getByRole('radio', { name: 'Kugelschreiber' })).toBeChecked();
    await expect(dialog.getByRole('radio', { name: 'Blau' })).toBeChecked();
  });

  test('keys 1 and 2 take the Stift and the Textmarker; 3 and 4 do nothing', async ({ page }) => {
    await newCourse(page);
    await page.keyboard.press('2');
    await expect(marker(page)).toHaveAttribute('aria-pressed', 'true');
    await page.keyboard.press('e');
    await expect(page.locator('[data-action="tool.eraser"]')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await page.keyboard.press('3');
    await page.keyboard.press('4');
    await expect(page.locator('[data-action="tool.eraser"]')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.keyboard.press('1');
    await expect(stift(page)).toHaveAttribute('aria-pressed', 'true');
  });
});

test.describe('writing with a pen', () => {
  test.use({ viewport: { width: 1280, height: 800 } });
  // The pen comes through CDP, which only Chromium has.
  test.skip(({ browserName }) => browserName !== 'chromium', 'pen input through CDP');

  test('the Stift and the Textmarker each save their stroke once at pen-up, nothing under the pen', async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    await editorReady(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    const x = stage.x + stage.width * 0.3;

    await probe(page);
    await path(cdp, dash(x, stage.y + 200));
    await expect.poll(() => saved(page)).toEqual([1]);
    await marker(page).click();
    await path(cdp, dash(x, stage.y + 300));
    await expect.poll(() => saved(page)).toEqual([2]);

    const adds = (await calls(page)).filter((c) => c.op === 'ink.add');
    expect(adds).toHaveLength(2);
    expect(adds.every((c) => !c.down)).toBe(true);
    expect(await mutations(page)).toEqual([]);
    // Füller in Tinte (tool 0, ink 0), then the Textmarker in Gelb (tool 3, colour 16).
    expect(await storedStyles(page)).toEqual([
      { tool: 0, colour: 0 },
      { tool: 3, colour: 16 },
    ]);
    expect(errors).toEqual([]);
  });
});
