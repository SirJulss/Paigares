// Exportieren against the MockBackend (docs/screens/export.md, acceptance criteria 1 to 11 and
// the states of its table). The mock writes a small placeholder file; what is inside a PDF or a
// PNG is the core's (crates/export) and its own tests'. Here: the surface, the order of choose
// and run, the progress card, the end of a job and its failures.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { calls, core, hold, mutations, probe } from './editor-probe';
import { openLectureToCheck, panelOf } from './typeset-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

const sheet = (page: Page) => page.getByRole('dialog', { name: /exportieren/ });
const thumbs = (page: Page) => sheet(page).getByRole('checkbox', { name: /^Seite / });
const all = (page: Page) => sheet(page).getByRole('checkbox', { name: 'Alles exportieren' });
const run = (page: Page) => sheet(page).locator('[data-action="export.run"]');
const card = (page: Page) => page.locator('.card');

async function openExport(page: Page) {
  await page.locator('[data-action="more.open"]').click();
  await page.getByRole('menuitem', { name: 'Exportieren…' }).click();
  await expect(thumbs(page).first()).toBeVisible();
}

test.describe('the surface (criteria 1, 2, 5)', () => {
  test('opens with the last format, every page checked, and keeps the count', async ({ page }) => {
    await openLectureToCheck(page);
    await openExport(page);
    await expect(
      sheet(page).getByRole('heading', { name: 'Vorlesung 8 exportieren' }),
    ).toBeVisible();
    await expect(sheet(page).getByRole('radio', { name: /Lern-PDF/ })).toBeChecked();
    await expect(sheet(page).getByRole('radio', { name: /Lern-PDF/ })).toBeFocused();
    await expect(thumbs(page)).toHaveCount(3);
    for (const t of await thumbs(page).all())
      await expect(t).toHaveAttribute('aria-checked', 'true');
    await expect(sheet(page).getByText('3 von 3 Seiten')).toBeVisible();
    await expect(all(page)).toBeChecked();

    // One page off: Alles exportieren is mixed.
    await thumbs(page).nth(1).click();
    await expect(sheet(page).getByText('2 von 3 Seiten')).toBeVisible();
    expect(await all(page).evaluate((el) => (el as HTMLInputElement).indeterminate)).toBe(true);
    await all(page).check();
    await expect(sheet(page).getByText('3 von 3 Seiten')).toBeVisible();
    // Shift extends a range from the last page toggled.
    await thumbs(page).first().click();
    await thumbs(page)
      .nth(2)
      .click({ modifiers: ['Shift'] });
    await expect(sheet(page).getByText('0 von 3 Seiten')).toBeVisible();

    // Nothing selected: the button stays enabled and says why nothing happens.
    await run(page).click();
    await expect(sheet(page).getByText('Wähle mindestens eine Seite.')).toBeVisible();
    await expect(run(page)).toBeEnabled();

    // The format names the button; the note shows only where readings would be ink.
    await all(page).check();
    await expect(sheet(page).getByText(/Lesarten sind ungeprüft/)).toBeVisible();
    await sheet(page)
      .getByRole('radio', { name: /Bild \(PNG\)/ })
      .check();
    await expect(run(page)).toHaveText('3 Bilder exportieren');
    await expect(sheet(page).getByText(/Lesarten sind ungeprüft/)).toHaveCount(0);
    await thumbs(page).nth(0).click();
    await thumbs(page).nth(1).click();
    await expect(run(page)).toHaveText('Bild exportieren');
    await sheet(page)
      .getByRole('radio', { name: /LaTeX-Projekt/ })
      .check();
    await expect(run(page)).toHaveText('LaTeX-Projekt exportieren');
    await expect(sheet(page).getByText(/Lesarten sind ungeprüft/)).toBeVisible();
  });

  test('Zuerst prüfen closes the surface and opens the panel on the readings to check', async ({
    page,
  }) => {
    // The panel was closed: with the check list open before its document is there, an effect once
    // ran for ever, which only the page's errors showed (review of 23 December 2026, finding 8).
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await openLectureToCheck(page);
    await openExport(page);
    await sheet(page).getByRole('button', { name: 'Zuerst prüfen' }).click();
    await expect(sheet(page)).toHaveCount(0);
    await expect(panelOf(page)).toBeVisible();
    await expect(
      panelOf(page).locator('header').getByRole('heading', { name: 'Lesarten prüfen' }),
    ).toBeVisible();
    await expect(panelOf(page).locator('button[data-block]').first()).toBeVisible();
    expect(errors).toEqual([]);
  });

  test('an empty lecture says so and offers nothing to export', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Kurs anlegen' }).click();
    await page.getByLabel('Name des Kurses').fill('Analysis');
    await page.getByLabel('Name des Kurses').press('Enter');
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await page.keyboard.press('Control+Shift+E');
    await expect(
      sheet(page).getByText(
        'In Vorlesung 1 steht noch nichts. Schreib zuerst etwas, dann kannst du sie exportieren.',
      ),
    ).toBeVisible();
    await expect(sheet(page).getByRole('radio')).toHaveCount(0);
  });
});

test.describe('the file (criteria 3, 4, 6)', () => {
  test('PNG of two pages is one ZIP, of one page one PNG; the format is remembered', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    await openExport(page);
    await sheet(page)
      .getByRole('radio', { name: /Bild \(PNG\)/ })
      .check();
    await thumbs(page).nth(2).click();
    const zip = page.waitForEvent('download');
    await run(page).click();
    expect((await zip).suggestedFilename()).toBe(
      'Theoretische Informatik, Vorlesung 8, Seiten.zip',
    );
    await expect(page.locator('.toast')).toContainText(
      '2 Bilder gespeichert: Theoretische Informatik, Vorlesung 8, Seiten.zip',
    );
    expect((await core<{ export_format: string }>(page, 'prefs.get')).export_format).toBe('png');

    await openExport(page);
    await expect(sheet(page).getByRole('radio', { name: /Bild \(PNG\)/ })).toBeChecked();
    await thumbs(page).nth(0).click();
    await thumbs(page).nth(2).click();
    const png = page.waitForEvent('download');
    await run(page).click();
    expect((await png).suggestedFilename()).toBe(
      'Theoretische Informatik, Vorlesung 8, Seite 2.png',
    );
  });

  test('the file is chosen before the export runs; a cancelled choice writes nothing', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    await probe(page);
    // A save dialog the person closes: the mock has none, so the test answers for it.
    await page.evaluate(() => {
      const mock = (
        globalThis as unknown as Record<
          string,
          { call: (o: string, a: object) => Promise<unknown> }
        >
      )['paigaresMock'];
      if (!mock) return;
      const call = mock.call.bind(mock);
      mock.call = (op, args) =>
        op === 'export.choose' && (globalThis as Record<string, unknown>)['cancelChoice']
          ? Promise.resolve({ choice: 'cancelled' })
          : call(op, args);
    });
    await page.evaluate(() => ((globalThis as Record<string, unknown>)['cancelChoice'] = true));
    await openExport(page);
    await run(page).click();
    await expect(run(page)).toBeFocused();
    await expect(sheet(page)).toBeVisible();
    expect((await calls(page)).map((c) => c.op)).not.toContain('export.run');

    await page.evaluate(() => ((globalThis as Record<string, unknown>)['cancelChoice'] = false));
    const file = page.waitForEvent('download');
    await sheet(page)
      .getByRole('radio', { name: /Handschrift-PDF/ })
      .check();
    await run(page).click();
    expect((await file).suggestedFilename()).toBe(
      'Theoretische Informatik, Vorlesung 8, Handschrift.pdf',
    );
    const ops = (await calls(page)).map((c) => c.op);
    expect(ops.indexOf('export.choose')).toBeLessThan(ops.indexOf('export.run'));
    // The surface closed once the file was chosen; focus went back to ⋮.
    await expect(sheet(page)).toHaveCount(0);
    await expect(page.locator('[data-action="more.open"]')).toBeFocused();
  });
});

test.describe('the job (criteria 7, 8)', () => {
  test('the progress card, and Abbrechen leaves nothing behind', async ({ page }) => {
    // 250 ms per page: the card shows long enough to read and to cancel.
    await openLectureToCheck(page, 'mock=export');
    await openExport(page);
    let downloaded = false;
    await run(page).click();
    await expect(card(page)).toContainText('Vorlesung 8 exportieren');
    await expect(card(page)).toContainText(/Seite [0-2] von 3/);
    page.on('download', () => (downloaded = true));
    await card(page).getByRole('button', { name: 'Abbrechen' }).click();
    await expect(card(page)).toHaveCount(0);
    await page.waitForTimeout(1500);
    expect(downloaded).toBe(false);
    await expect(page.locator('.toast')).toHaveCount(0);
  });

  test('a write failure says what is safe and tries again with the save dialog', async ({
    page,
  }) => {
    await openLectureToCheck(page, 'mock=export-writefail');
    await openExport(page);
    await run(page).click();
    await expect(card(page)).toContainText('Die Datei ließ sich nicht speichern.');
    await expect(card(page)).toContainText(
      'Deine Notizen sind unverändert. Wähle einen anderen Ordner oder gib Speicher frei.',
    );
    await probe(page);
    await card(page).getByRole('button', { name: 'Erneut versuchen' }).click();
    await expect(card(page)).toContainText('Die Datei ließ sich nicht speichern.');
    expect((await calls(page)).map((c) => c.op)).toEqual(
      expect.arrayContaining(['export.choose', 'export.run']),
    );
    await card(page).getByRole('button', { name: 'Schließen' }).click();
    await expect(card(page)).toHaveCount(0);
  });

  test('a typeset failure offers the handwriting PDF, which works', async ({ page }) => {
    await openLectureToCheck(page, 'mock=export-typesetfail');
    await openExport(page);
    await run(page).click();
    await expect(card(page)).toContainText('Das Lern-PDF ließ sich nicht erstellen.');
    await expect(card(page)).toContainText('Exportiere die Seiten als Handschrift-PDF.');
    const file = page.waitForEvent('download');
    await card(page).getByRole('button', { name: 'Als Handschrift-PDF exportieren' }).click();
    expect((await file).suggestedFilename()).toBe(
      'Theoretische Informatik, Vorlesung 8, Handschrift.pdf',
    );
    await expect(page.locator('.toast')).toContainText('PDF gespeichert');
  });
});

test.describe('with a pen', () => {
  test.skip(({ browserName }) => browserName !== 'chromium', 'pen input through CDP');

  test('the student writes while an export runs; the card waits for the lift (criterion 7)', async ({
    page,
  }) => {
    await openLectureToCheck(page, 'mock=export&latency=300');
    await openExport(page);
    await run(page).click();
    await expect(card(page)).toBeVisible();
    await probe(page);
    const cdp = await page.context().newCDPSession(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await hold(page, cdp, stage.x + 60, stage.y + stage.height - 80, 900);
    expect((await calls(page)).filter((c) => c.down)).toEqual([]);
    expect(await mutations(page)).toEqual([]);
    // The ink is saved; the export goes on.
    await expect(page.locator('.toast')).toContainText('PDF gespeichert', { timeout: 10_000 });
  });
});

test.describe('keyboard and screen readers (criteria 9, 10)', () => {
  test('Mod+Shift+E, arrows, Tab, Space, Mod+Enter; Esc returns focus to ⋮', async ({ page }) => {
    await openLectureToCheck(page);
    await page.keyboard.press('Control+Shift+E');
    await expect(sheet(page).getByRole('radio', { name: /Lern-PDF/ })).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(sheet(page).getByRole('radio', { name: /Handschrift-PDF/ })).toBeChecked();
    await page.keyboard.press('Tab');
    await expect(all(page)).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(thumbs(page).first()).toBeFocused();
    await page.keyboard.press('ArrowRight');
    await expect(thumbs(page).nth(1)).toBeFocused();
    await page.keyboard.press('Space');
    await expect(thumbs(page).nth(1)).toHaveAttribute('aria-checked', 'false');
    // The count is a polite live region.
    await expect(sheet(page).locator('[aria-live="polite"]')).toHaveText('2 von 3 Seiten');
    await page.keyboard.press('Escape');
    await expect(sheet(page)).toHaveCount(0);
    await expect(page.locator('[data-action="more.open"]')).toBeFocused();

    // Only a format that was exported is remembered: closing kept the Lern-PDF.
    await page.keyboard.press('Control+Shift+E');
    await expect(sheet(page).getByRole('radio', { name: /Lern-PDF/ })).toBeChecked();
    const file = page.waitForEvent('download');
    await page.keyboard.press('Control+Enter');
    expect((await file).suggestedFilename()).toBe('Theoretische Informatik, Vorlesung 8.pdf');
  });
});

test.describe('widths and accessibility (criterion 11)', () => {
  for (const [width, height] of [
    [360, 800],
    [412, 915],
    [800, 1280],
    [1280, 800],
    [1920, 1080],
  ] as const) {
    test(`nothing scrolls sideways at ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await openLectureToCheck(page);
      await page.keyboard.press('Control+Shift+E');
      await expect(thumbs(page).first()).toBeVisible();
      await sheet(page).evaluate((el) =>
        Promise.all(el.getAnimations().map((a) => a.finished.catch(() => undefined))),
      );
      const overflow = await sheet(page).evaluate((el) => el.scrollWidth - el.clientWidth);
      expect(overflow).toBe(0);
      const box = await sheet(page).boundingBox();
      expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(width);
    });
  }

  for (const scheme of ['light', 'dark'] as const) {
    test(`axe finds nothing serious or critical (${scheme})`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await openLectureToCheck(page);
      await openExport(page);
      const { violations } = await new AxeBuilder({ page })
        .include('dialog')
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
      const serious = violations.filter((v) => v.impact === 'serious' || v.impact === 'critical');
      expect(serious.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    });
  }
});
