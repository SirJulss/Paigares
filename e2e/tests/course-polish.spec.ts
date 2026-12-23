// The Kurs screen after the first loop of the fresh beauty round (docs/screens/course.md,
// docs/reviews/course/2026-12-13-2/): the document title names the course, the newest lecture
// reads as one unit, one left edge for the title and the grid, the rename on touch, the paper
// popover on a phone, the error state without a frame, Mitschreiben in reach after scrolling and
// five columns on a wide screen.

import { expect, test, type Page } from '@playwright/test';

const FIRST = 'Theoretische Informatik';
const BOGUS = '00000000000000000000000000';

async function openCourse(page: Page, name = FIRST) {
  await page.goto('/?mock=demo');
  await page.getByRole('link', { name: new RegExp(`^${name}`) }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
}

const list = (page: Page) => page.getByRole('list', { name: 'Vorlesungen' });
const sheet = (page: Page, n: number, lecture = 8) =>
  page.getByRole('link', { name: `Seite ${n} von Vorlesung ${lecture}` });

test.describe('Kurs: document title', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

  test('the document title names the course and goes back on leaving it', async ({ page }) => {
    await page.goto('/?mock=demo');
    const before = await page.title();
    await page.getByRole('link', { name: new RegExp(`^${FIRST}`) }).click();
    await expect(page).toHaveTitle(new RegExp(`^${FIRST}`));
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Kurse');
    await expect(page).toHaveTitle(before);
  });
});

for (const { width, height, touch } of [
  { width: 412, height: 915, touch: true },
  { width: 800, height: 1280, touch: true },
  { width: 1280, height: 800, touch: false },
]) {
  test.describe(`Kurs at ${width} × ${height}`, () => {
    test.use({ locale: 'de-DE', viewport: { width, height }, hasTouch: touch });

    test('the newest lecture is one unit: a caption over its pages, a page label under each', async ({
      page,
    }) => {
      await openCourse(page);
      const newest = list(page).locator('li').first();
      const caption = await newest.getByText('Vorlesung 8', { exact: true }).boundingBox();
      const sheets = newest.getByRole('link');
      const count = await sheets.count();
      expect(count).toBeGreaterThanOrEqual(2);
      for (let i = 0; i < count; i++) {
        const link = sheets.nth(i);
        const name = (await link.getAttribute('aria-label')) ?? '';
        // "Seite 3", or "Seiten 1–2" for a stacked sheet (loop 1).
        const label = /^(Seiten? [\d–]+) /.exec(name)?.[1] ?? '';
        expect(label).not.toBe('');
        // Where the row does not hold the whole lecture: "Seite 2 von 3".
        await expect(link.getByText(new RegExp(`^${label}( von \\d+)?$`))).toBeVisible();
        const box = await link.locator('.sheet').boundingBox();
        // The caption sits above the pages, so no page stands without one.
        expect((caption?.y ?? 9999) + (caption?.height ?? 0)).toBeLessThanOrEqual(box?.y ?? 0);
      }
    });

    test('the title, the meta line and the grid share one left edge', async ({ page }) => {
      await openCourse(page);
      const h1 = await page.getByRole('heading', { level: 1 }).boundingBox();
      const meta = await page.locator('p.meta').boundingBox();
      const first = await list(page).locator('.sheet').first().boundingBox();
      const caption = await list(page).getByText('Vorlesung 8', { exact: true }).boundingBox();
      // Phones start the grid on the screen margin instead (loop 1, course-polish-2.spec.ts).
      const edge =
        width < 600
          ? ((await page.locator('[data-action="nav.back"] svg').boundingBox())?.x ?? 0)
          : (h1?.x ?? 0);
      expect(Math.abs((h1?.x ?? 0) - (meta?.x ?? 99))).toBeLessThanOrEqual(1);
      expect(Math.abs(edge - (first?.x ?? 99))).toBeLessThanOrEqual(1);
      expect(Math.abs(edge - (caption?.x ?? 99))).toBeLessThanOrEqual(1);
    });

    test('the error state has no frame and its text and button on the title edge', async ({
      page,
    }) => {
      await page.goto(`/?mock=demo#/course/${BOGUS}`);
      const h1 = await page.getByRole('heading', { level: 1 }).boundingBox();
      await expect(page.locator('.screen-frame')).toHaveCount(0);
      const text = await page
        .getByText('Deine Notizen sind auf diesem Gerät sicher.')
        .boundingBox();
      const retry = await page.getByRole('button', { name: 'Erneut versuchen' }).boundingBox();
      expect(Math.abs((h1?.x ?? 0) - (text?.x ?? 99))).toBeLessThanOrEqual(1);
      expect(Math.abs((h1?.x ?? 0) - (retry?.x ?? 99))).toBeLessThanOrEqual(1);
    });
  });
}

for (const { width, height } of [
  { width: 800, height: 1280 },
  { width: 1280, height: 800 },
  { width: 1920, height: 1080 },
]) {
  test.describe(`Kurs scrolled at ${width} × ${height}`, () => {
    test.use({ locale: 'de-DE', viewport: { width, height } });

    test('Mitschreiben and ⋮ stay in reach after scrolling to the end', async ({ page }) => {
      await openCourse(page);
      await list(page).getByRole('link').last().scrollIntoViewIfNeeded();
      await page.evaluate(() => scrollTo({ top: document.documentElement.scrollHeight }));
      expect(await page.evaluate(() => scrollY)).toBeGreaterThan(100);
      for (const action of ['lecture.start', 'more.open', 'nav.back']) {
        await expect(page.locator(`[data-action="${action}"]`)).toBeInViewport({ ratio: 1 });
      }
    });

    test('a focused tile is never hidden under the header', async ({ page }) => {
      await openCourse(page);
      await page.evaluate(() => scrollTo({ top: document.documentElement.scrollHeight }));
      await page.locator('[data-action="more.open"]').focus();
      await page.keyboard.press('Tab');
      // The grid's stop is the newest lecture's last page, at the top of the list.
      await expect(sheet(page, 3)).toBeFocused();
      const header = await page.locator('.screen-header').boundingBox();
      const box = await sheet(page, 3).boundingBox();
      expect(box?.y ?? 0).toBeGreaterThanOrEqual((header?.y ?? 0) + (header?.height ?? 0) - 1);
    });
  });
}

test.describe('Kurs on a wide screen, 1920 × 1080', () => {
  test.use({ locale: 'de-DE', viewport: { width: 1920, height: 1080 } });

  test('the grid has five columns and larger sheets than at 1280', async ({ page }) => {
    await openCourse(page);
    const lefts = await list(page)
      .locator('li:not(:first-child) .sheet')
      .evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().left)));
    expect(new Set(lefts).size).toBe(5);
    const wide = (await list(page).locator('.sheet').first().boundingBox())?.width ?? 0;
    await page.setViewportSize({ width: 1280, height: 800 });
    await expect
      .poll(async () => (await list(page).locator('.sheet').first().boundingBox())?.width ?? 0)
      .toBeLessThan(wide - 20);
  });
});

test.describe('Kurs rename on a touch tablet, 800 × 1280', () => {
  test.use({ locale: 'de-DE', viewport: { width: 800, height: 1280 }, hasTouch: true });

  test('a touch device shows no keyboard hint, also when a mouse opened the rename', async ({
    page,
  }) => {
    await openCourse(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menu').locator('[data-action="course.rename"]').click();
    await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toBeFocused();
    await expect(page.getByText('Enter speichert, Esc bricht ab.')).toHaveCount(0);
  });

  test('a key pressed before the rename brings the hint back', async ({ page }) => {
    await openCourse(page);
    await page.locator('[data-action="more.open"]').focus();
    await page.keyboard.press('Enter');
    await page.getByRole('menu').locator('[data-action="course.rename"]').focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toBeFocused();
    await expect(page.getByText('Enter speichert, Esc bricht ab.')).toBeVisible();
  });
});

test.describe('Kurs rename on a phone, 412 × 915 with touch', () => {
  test.use({ locale: 'de-DE', viewport: { width: 412, height: 915 }, hasTouch: true });

  async function startRename(page: Page) {
    await openCourse(page);
    await page.locator('[data-action="more.open"]').tap();
    await page.getByRole('menu').locator('[data-action="course.rename"]').tap();
    await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toBeFocused();
  }

  test('no keyboard hint with touch: the meta line stays as it was', async ({ page }) => {
    await openCourse(page);
    const meta = page.locator('p.meta');
    const before = (await meta.textContent())?.trim();
    await page.locator('[data-action="more.open"]').tap();
    await page.getByRole('menu').locator('[data-action="course.rename"]').tap();
    await expect(page.getByRole('textbox', { name: 'Name des Kurses' })).toBeFocused();
    await expect(page.getByText('Enter speichert, Esc bricht ab.')).toHaveCount(0);
    await expect(page.getByText('Tippe daneben, um zu speichern.')).toHaveCount(0);
    await expect(meta).toHaveText(before ?? '');
  });

  test('the keyboard’s Enter (Fertig) saves', async ({ page }) => {
    await startRename(page);
    await page.keyboard.press('Control+A');
    await page.keyboard.type('Logik');
    await page.keyboard.press('Enter');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Logik');
  });

  test('the system back cancels the rename: nothing is saved', async ({ page }) => {
    await startRename(page);
    await page.keyboard.press('Control+A');
    await page.keyboard.type('Ein anderer Name');
    await page.goBack();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Kurse');
    await expect(page.locator('.screen-row .name').first()).toHaveText(FIRST);
  });

  test('the paper popover leaves the meta line and the newest row in view', async ({ page }) => {
    await openCourse(page);
    await expect(sheet(page, 3)).toBeVisible();
    await page.locator('[data-action="more.open"]').tap();
    await page.getByRole('menu').locator('[data-action="course.paper"]').tap();
    const dialog = await page.getByRole('dialog').boundingBox();
    const meta = await page.locator('p.meta').boundingBox();
    const caption = await list(page).getByText('Vorlesung 8', { exact: true }).boundingBox();
    const row = await sheet(page, 3).boundingBox();
    const top = dialog?.y ?? 0;
    expect((meta?.y ?? 9999) + (meta?.height ?? 0)).toBeLessThanOrEqual(top);
    expect((caption?.y ?? 9999) + (caption?.height ?? 0)).toBeLessThanOrEqual(top);
    expect((row?.y ?? 9999) + (row?.height ?? 0)).toBeLessThanOrEqual(top);
    // Mitschreiben at the foot stays visible under it.
    const foot = await page.locator('[data-action="lecture.start"]').boundingBox();
    expect(top + (dialog?.height ?? 0)).toBeLessThanOrEqual(foot?.y ?? 0);
  });
});
