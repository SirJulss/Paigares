// Screen-level behaviour from the rework of 13 December 2026 (docs/screens/{library,course,
// editor,settings}.md): where the phone states put their message and action, focus after Esc,
// the course rename (Esc restores, hit area), the course's loading and error states, the
// editor's error state, the one-row ink swatches and the settings' right edge.

import { expect, test, type Page } from '@playwright/test';

const BOGUS = '00000000000000000000000000';

async function openFirstCourse(page: Page) {
  await page.goto('/?mock=demo');
  await page.locator('.screen-row').first().click();
  await expect(page.locator('[data-action="lecture.start"]').first()).toBeVisible();
}

test.describe('Bibliothek on a phone, 412 × 915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true, locale: 'de-DE' });

  test('the empty state puts its message under the title and its action at the foot', async ({
    page,
  }) => {
    await page.goto('/?mock=empty');
    const message = await page.getByRole('heading', { name: 'Noch keine Kurse' }).boundingBox();
    expect(message?.y ?? 915).toBeLessThan(915 * 0.25);
    const create = await page.getByRole('button', { name: 'Kurs anlegen' }).boundingBox();
    expect(create?.y ?? 0).toBeGreaterThanOrEqual(915 * 0.6);
  });

  test('the error state puts its message under the title and Erneut versuchen at the foot', async ({
    page,
  }) => {
    await page.goto('/?mock=fail');
    const heading = await page.getByRole('heading', { level: 2 }).boundingBox();
    expect(heading?.y ?? 915).toBeLessThan(915 * 0.25);
    const retry = await page.getByRole('button', { name: 'Erneut versuchen' }).boundingBox();
    expect(retry?.y ?? 0).toBeGreaterThanOrEqual(915 * 0.6);
  });

  test('creating puts the field in a surface under the title, the buttons at the foot', async ({
    page,
  }) => {
    await page.goto('/?mock=empty');
    await page.getByRole('button', { name: 'Kurs anlegen' }).click();
    const field = page.getByLabel('Name des Kurses');
    await expect(field).toBeFocused();
    // The message gives way to the field (the same form as from ⋮, library-layout.spec.ts).
    await expect(page.getByText('Lege für jede Vorlesungsreihe einen Kurs an.')).toHaveCount(0);
    const surface = page.locator('.fields');
    await expect(surface.getByLabel('Name des Kurses')).toBeVisible();
    expect((await field.boundingBox())?.y ?? 915).toBeLessThan(915 * 0.35);
    const submit = await page.getByRole('button', { name: 'Kurs anlegen' }).boundingBox();
    expect(submit?.y ?? 0).toBeGreaterThanOrEqual(915 * 0.6);
  });
});

test.describe('Bibliothek, focus after Esc', () => {
  test.use({ locale: 'de-DE' });

  test('Esc in the first-start form returns to Kurs anlegen', async ({ page }) => {
    await page.goto('/?mock=empty');
    await page.getByRole('button', { name: 'Kurs anlegen' }).click();
    await expect(page.getByLabel('Name des Kurses')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('button', { name: 'Kurs anlegen' })).toBeFocused();
  });

  test('Esc in the ⋮ menu and in the form opened from it returns to ⋮', async ({ page }) => {
    await page.goto('/?mock=demo');
    const more = page.locator('[data-action="more.open"]');
    await more.click();
    await expect(page.getByRole('menu')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await expect(more).toBeFocused();

    await more.click();
    await page.getByRole('menu').locator('[data-action="course.create"]').click();
    await expect(page.getByLabel('Name des Kurses')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.getByLabel('Name des Kurses')).toHaveCount(0);
    await expect(more).toBeFocused();
  });

  test('the course name field carries its registry action', async ({ page }) => {
    await page.goto('/?mock=empty');
    await page.getByRole('button', { name: 'Kurs anlegen' }).click();
    await expect(page.getByLabel('Name des Kurses')).toHaveAttribute(
      'data-action',
      'course.create',
    );
  });
});

test.describe('Kurs', () => {
  test.use({ locale: 'de-DE' });

  test('Esc in the rename restores the old name and returns to ⋮', async ({ page }) => {
    await openFirstCourse(page);
    const title = page.getByRole('heading', { level: 1 });
    const old = (await title.textContent())?.trim() ?? '';
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menu').locator('[data-action="course.rename"]').click();
    const field = page.getByRole('textbox', { name: 'Name des Kurses' });
    await expect(field).toBeFocused();
    await page.keyboard.type('Ein anderer Name');
    await page.keyboard.press('Escape');
    await expect(field).toHaveCount(0);
    await expect(title).toHaveText(old);
    await expect(page.locator('[data-action="more.open"]')).toBeFocused();
    // Nothing was sent: back in the library the course keeps its old name.
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('.screen-row .name').first()).toHaveText(old);
  });

  test('Enter in the rename saves the typed name', async ({ page }) => {
    await openFirstCourse(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menu').locator('[data-action="course.rename"]').click();
    await page.keyboard.press('Control+A');
    await page.keyboard.type('Logik');
    await page.keyboard.press('Enter');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Logik');
  });

  test('while renaming the page keeps its H1 and the field is a full target', async ({ page }) => {
    await openFirstCourse(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menu').locator('[data-action="course.rename"]').click();
    const field = page.getByRole('textbox', { name: 'Name des Kurses' });
    const box = await field.boundingBox();
    // Desktop Chrome has a mouse only: 40 px.
    expect(box?.height ?? 0).toBeGreaterThanOrEqual(40);
    await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1);
    await expect(page.getByText('Enter speichert, Esc bricht ab.')).toBeVisible();
  });

  test('while the course loads, Mitschreiben and ⋮ are not live', async ({ page }) => {
    await page.goto('/?mock=demo&latency=1500');
    await page.locator('.screen-row').first().click({ timeout: 10_000 });
    await expect(page.locator('.title-skeleton')).toBeVisible();
    await expect(page.locator('[data-action="lecture.start"]')).toBeHidden();
    await expect(page.locator('[data-action="more.open"]')).toBeHidden();
    await expect(page.locator('[data-action="lecture.start"]')).toBeVisible({ timeout: 10_000 });
    await expect(page.locator('[data-action="more.open"]')).toBeVisible();
  });

  test('the error state keeps the header ‹ and offers only Erneut versuchen', async ({ page }) => {
    await page.goto(`/?mock=demo#/course/${BOGUS}`);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(
      'Der Kurs lässt sich nicht öffnen',
    );
    await expect(page.locator('[data-action="nav.back"]')).toBeVisible();
    const alert = page.getByRole('alert');
    await expect(alert.getByRole('button')).toHaveText(['Erneut versuchen']);
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Kurse');
  });
});

test.describe('Kurs header on a phone, 412 × 915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true, locale: 'de-DE' });

  test('name and meta line share one left edge, the grid the margin; the top padding is the gutter', async ({
    page,
  }) => {
    await openFirstCourse(page);
    const h1 = await page.getByRole('heading', { level: 1 }).boundingBox();
    const meta = await page.locator('p.meta').boundingBox();
    const row = await page
      .getByRole('list', { name: 'Vorlesungen' })
      .getByRole('link')
      .first()
      .boundingBox();
    expect(Math.abs((h1?.x ?? 0) - (meta?.x ?? 99))).toBeLessThanOrEqual(1);
    // On a phone the grid starts on the screen margin, ‹'s icon edge (docs/screens/course.md,
    // fresh round, loop 1 of the course round).
    const icon = await page.locator('[data-action="nav.back"] svg').boundingBox();
    expect(Math.abs((row?.x ?? 0) - (icon?.x ?? 99))).toBeLessThanOrEqual(1);
    const back = await page.locator('[data-action="nav.back"]').boundingBox();
    expect(back?.y ?? 0).toBeGreaterThanOrEqual(16);
  });
});

test.describe('Editor', () => {
  test.use({ locale: 'de-DE' });

  test('the error state has a heading, Erneut versuchen and no made-up lecture number', async ({
    page,
  }) => {
    await page.goto(`/?mock=demo#/course/${BOGUS}/lecture/${BOGUS}`);
    await expect(
      page.getByRole('heading', { name: 'Die Vorlesung lässt sich nicht öffnen' }),
    ).toBeVisible();
    await expect(page.getByRole('alert').getByRole('button')).toHaveText(['Erneut versuchen']);
    await expect(page.locator('[data-action="nav.back"]')).toBeVisible();
    expect(await page.locator('main').innerHTML()).not.toContain('Vorlesung 0');
  });

  test('the pen popover shows the seven inks in one row and no pressure hint', async ({ page }) => {
    await openFirstCourse(page);
    await page
      .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
      .first()
      .click();
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await page.locator('[data-action="pen.main"]').click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await expect(dialog.getByText('Der Füller reagiert auf Druck.')).toHaveCount(0);
    const tops = await dialog
      .locator('.swatch')
      .evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().top)));
    expect(tops).toHaveLength(7);
    expect(new Set(tops).size).toBe(1);
  });
});

test.describe('Editor on a phone, 360 × 800 with touch', () => {
  test.use({ viewport: { width: 360, height: 800 }, hasTouch: true, locale: 'de-DE' });

  // Bar round of 20 December 2026: the popover keeps the page's 16 px margins, which leaves no
  // room for seven 48 px targets in one row on 360 px; the inks wrap into four and three rather
  // than shrink.
  test('the seven inks keep 48 px targets inside the page’s margins', async ({ page }) => {
    await openFirstCourse(page);
    await page
      .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
      .first()
      .click();
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await page.locator('[data-action="pen.main"]').click();
    const boxes = await page
      .getByRole('dialog')
      .locator('.swatch')
      .evaluateAll((els) =>
        els.map((el) => {
          const r = el.getBoundingClientRect();
          return { top: Math.round(r.top), width: r.width, right: r.right };
        }),
      );
    expect(boxes).toHaveLength(7);
    expect(new Set(boxes.map((b) => b.top)).size).toBe(2);
    for (const b of boxes) {
      expect(b.width).toBeGreaterThanOrEqual(48);
      expect(b.right).toBeLessThanOrEqual(360 - 16);
    }
  });

  test('the Lasso from ⋮ shows on ⋮ and the selection bar can end it', async ({ page }) => {
    await openFirstCourse(page);
    await page
      .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
      .first()
      .click();
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    const more = page.locator('[data-action="more.open"]');
    await expect(more).not.toHaveClass(/active/);
    await more.click();
    await page.getByRole('menu').locator('[data-action="tool.lasso"]').click();
    await expect(more).toHaveClass(/active/);

    // Lasso the demo ink at the top of the first page.
    const box = await page.locator('.stage').boundingBox();
    if (!box) throw new Error('no stage');
    const at = (fx: number, fy: number) =>
      [box.x + fx * box.width, box.y + fy * box.width] as const;
    const start = at(0.06, 0.08);
    const path = [at(0.62, 0.08), at(0.62, 0.4), at(0.06, 0.4), start];
    await page.mouse.move(...start);
    await page.mouse.down();
    for (const p of path) await page.mouse.move(...p, { steps: 6 });
    await page.mouse.up();

    const bar = page.locator('.selection[role="toolbar"]');
    await expect(bar).toBeVisible();
    const end = bar.locator('[data-action="tool.lasso"]');
    await expect(end).toHaveAttribute('aria-pressed', 'true');
    await end.click();
    await expect(bar).toHaveCount(0);
    await expect(more).not.toHaveClass(/active/);
    await expect(page.locator('[data-action="pen.main"]')).toHaveAttribute('aria-pressed', 'true');
  });
});

test.describe('Einstellungen at 800 × 1280', () => {
  test.use({ viewport: { width: 800, height: 1280 }, locale: 'de-DE' });

  test('the Gesten switches end on the Stift und Textmarker card’s right edge', async ({
    page,
  }) => {
    await page.goto('/?mock=demo#/settings');
    const card = await page.locator('ul.pens').boundingBox();
    const tracks = await page
      .locator('.rows .track')
      .evaluateAll((els) => els.map((el) => el.getBoundingClientRect().right));
    expect(tracks.length).toBeGreaterThan(0);
    for (const right of tracks) {
      expect(Math.abs(right - ((card?.x ?? 0) + (card?.width ?? 0)))).toBeLessThanOrEqual(1);
    }
  });

  test('Gesten sits as close to its first switch as Stift und Textmarker to its card', async ({
    page,
  }) => {
    // Round 1 of 13 December 2026: about 46 px under Gesten against 13 px under Stifte.
    await page.goto('/?mock=demo#/settings');
    const gap = await page.evaluate(() => {
      const [pens, gestures] = [...document.querySelectorAll('.settings h3')];
      const card = document.querySelector('ul.pens');
      const label = document.querySelector('.rows .text');
      if (!pens || !gestures || !card || !label) return null;
      return {
        pens: card.getBoundingClientRect().top - pens.getBoundingClientRect().bottom,
        gestures: label.getBoundingClientRect().top - gestures.getBoundingClientRect().bottom,
      };
    });
    expect(gap).not.toBeNull();
    expect(Math.abs((gap?.gestures ?? 99) - (gap?.pens ?? 0))).toBeLessThanOrEqual(4);
  });

  test('an open pen puts Stiftart across the top and Farbe beside Breite', async ({
    page,
    browserName,
  }) => {
    // WebKit's classic scrollbar makes the column about 15 px narrower, below the pen editor's
    // 660 px container breakpoint, so the two-column layout of that width applies there.
    test.skip(browserName === 'webkit', 'WebKit: the scrollbar puts the column below 660 px');
    // Round 1 of 13 December 2026: the Stiftart column ended 30 px above Farbe and Breite.
    await page.goto('/?mock=demo#/settings');
    await page.locator('.pen-row').nth(0).click();
    const type = await page.locator('.pen-editor fieldset.type').boundingBox();
    const colour = await page.locator('.pen-editor fieldset.colour').boundingBox();
    const width = await page.locator('.pen-editor .width').boundingBox();
    if (!type || !colour || !width) throw new Error('pen editor not laid out');
    expect(colour.y).toBeGreaterThanOrEqual(type.y + type.height);
    expect(width.x).toBeGreaterThan(colour.x + colour.width);
    expect(Math.abs(width.y - colour.y)).toBeLessThanOrEqual(1);
    expect(Math.abs(width.y + width.height - (colour.y + colour.height))).toBeLessThanOrEqual(4);
  });
});
