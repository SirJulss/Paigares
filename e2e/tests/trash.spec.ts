// Papierkorb rework of 13 December 2026 (docs/screens/trash.md, open findings of the beauty
// round): on the phone the row actions take their own line under the meta, the skeleton rows
// are as tall as the ready rows, the header ⋮ and the row ⋮ do not stack in one column, and the
// row ⋮ shows a real tooltip that stays on the screen.

import { expect, test, type Locator, type Page } from '@playwright/test';

async function box(locator: Locator) {
  const b = await locator.boundingBox();
  if (!b) throw new Error('element has no box');
  return b;
}

const rowMore = (page: Page) => page.locator('.screen-row button[aria-haspopup="menu"]').first();
const headerMore = (page: Page) => page.locator('header [data-action="more.open"]');

for (const viewport of [
  { width: 412, height: 915, touch: true },
  { width: 1280, height: 800, touch: false },
]) {
  test.describe(`Papierkorb at ${viewport.width} × ${viewport.height}`, () => {
    test.use({
      viewport: { width: viewport.width, height: viewport.height },
      hasTouch: viewport.touch,
      locale: 'de-DE',
    });

    test('the header ⋮ and the row ⋮ sit in different columns', async ({ page }) => {
      await page.goto('/?mock=demo#/trash');
      await expect(rowMore(page)).toBeVisible();
      const header = await box(headerMore(page));
      const row = await box(rowMore(page));
      // Not on one vertical axis: the two glyphs are at least one target apart.
      expect(Math.abs(header.x + header.width / 2 - (row.x + row.width / 2))).toBeGreaterThan(
        row.width,
      );
    });

    test('the row ⋮ shows its tooltip on keyboard focus, inside the screen', async ({ page }) => {
      await page.goto('/?mock=demo#/trash');
      const restore = page.getByRole('button', { name: '„Vorlesung 8“ wiederherstellen' });
      await restore.focus();
      await page.keyboard.press('Tab');
      await expect(rowMore(page)).toBeFocused();
      const tooltip = rowMore(page).locator(
        'xpath=following-sibling::span[contains(@class,"tooltip")]',
      );
      await expect(tooltip).toBeVisible();
      await expect(tooltip).toHaveText('Mehr zu „Vorlesung 8“');
      const t = await box(tooltip);
      expect(t.x).toBeGreaterThanOrEqual(0);
      expect(t.x + t.width).toBeLessThanOrEqual(viewport.width);
    });

    // Round of 23 December 2026: a sliver of the tooltip showed behind the open menu.
    test('the tooltip goes when the row ⋮ opens its menu', async ({ page }) => {
      await page.goto('/?mock=demo#/trash');
      const tooltip = page.locator('.screen-row .tooltip').first();
      await rowMore(page).hover();
      if (!viewport.touch) await expect(tooltip).toBeVisible();
      await rowMore(page).click();
      await expect(page.getByRole('menu')).toBeVisible();
      await expect(tooltip).toBeHidden();
      await expect(rowMore(page)).toHaveAttribute('aria-expanded', 'true');
    });

    test('skeleton rows are as tall as the ready rows', async ({ page }) => {
      await page.goto('/?mock=demo&latency=1500#/trash');
      const skeleton = page.locator('section[aria-busy="true"] .screen-row').first();
      await expect(skeleton).toBeVisible();
      const loading = await box(skeleton);
      const ready = page.locator('.screen-row').filter({ hasText: 'Vorlesung 8' });
      await expect(ready).toBeVisible();
      const loaded = await box(ready);
      expect(Math.abs(loading.height - loaded.height)).toBeLessThanOrEqual(1);
      expect(Math.abs(loading.y - loaded.y)).toBeLessThanOrEqual(1);
    });
  });
}

test.describe('Papierkorb on a phone, 412 × 915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true, locale: 'de-DE' });

  test('Wiederherstellen and the row ⋮ take their own line under the meta', async ({ page }) => {
    await page.goto('/?mock=demo#/trash');
    const row = page.locator('.screen-row').filter({ hasText: 'Vorlesung 8' });
    const meta = await box(row.locator('.meta'));
    const name = await box(row.locator('.item-name'));
    const restore = await box(row.getByRole('button', { name: '„Vorlesung 8“ wiederherstellen' }));
    const more = await box(rowMore(page));
    expect(restore.y).toBeGreaterThanOrEqual(meta.y + meta.height - 1);
    expect(more.y).toBeGreaterThanOrEqual(meta.y + meta.height - 1);
    // The meta uses the full row width, so it wraps into at most two lines.
    expect(meta.width).toBeGreaterThan(name.width - 1);
    const line = parseFloat(
      await row.locator('.meta').evaluate((e) => getComputedStyle(e).lineHeight),
    );
    expect(meta.height).toBeLessThanOrEqual(line * 2 + 1);
  });
});

// Review finding ui-screens-2 of 14 December 2026: the Rückgängig of the restore toast took back
// the newest step of the journal, whatever that was. Failed before its fix: the new lecture went
// and Vorlesung 8 stayed restored.
test.describe('Papierkorb: the toast of a restore', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  type Mock = { call: (name: string, args: object) => Promise<unknown> };
  const numbers = (page: Page, course: string) =>
    page.evaluate(async (id) => {
      const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
      const got = (await mock.call('course.get', { course: id })) as {
        sections: { number: number }[];
      };
      return got.sections.map((s) => s.number).sort((a, b) => a - b);
    }, course);

  test('takes back that restore, also after Mitschreiben', async ({ page }) => {
    await page.goto('/?mock=demo#/trash');
    const restore = page.getByRole('button', { name: '„Vorlesung 8“ wiederherstellen' });
    await expect(restore).toBeVisible();
    const course = await page.evaluate(async () => {
      const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
      const trash = (await mock.call('trash.list', {})) as {
        items: { target: { kind: string; course?: string } }[];
      };
      return trash.items.find((i) => i.target.kind === 'section')?.target.course ?? '';
    });
    await restore.click();
    const toast = page.getByRole('status');
    await expect(toast).toContainText('ist wiederhergestellt');
    // A new lecture in that course: a newer step of the journal than the restore.
    await page.goto(`/?mock=demo#/course/${course}`);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Programmieren');
    const before = await numbers(page, course);
    expect(before).toContain(8);
    await page.locator('[data-action="lecture.start"]').click();
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    const created = (await numbers(page, course)).find((n) => !before.includes(n));
    expect(created).toBeDefined();
    await toast.getByRole('button', { name: 'Rückgängig' }).click();
    // Vorlesung 8 is back in the trash, and the new lecture stays.
    await expect
      .poll(() => numbers(page, course))
      .toEqual([...before.filter((n) => n !== 8), created].sort((a, b) => (a ?? 0) - (b ?? 0)));
  });
});
