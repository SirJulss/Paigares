// Exportieren against the MockBackend (docs/screens/export.md, acceptance criteria 1 to 11 and
// the states of its table). The mock writes a small placeholder file; what is inside a PDF or a
// PNG is the core's (crates/export) and its own tests'. Here: the surface, the order of choose
// and run, the progress card, the end of a job and its failures.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { photoPdf } from '../photo-pdf';
import {
  calls,
  core,
  count,
  hold,
  mutations,
  newCourse,
  placeOf,
  probe,
  setFaults,
} from './editor-probe';
import { blocksOf, openLectureToCheck, panelOf } from './typeset-probe';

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
    await all(page).check();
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

  // Round of 23 December 2026: the note counted the readings of the whole lecture, also when the
  // pages they stand on were left out.
  test('the note counts the readings of the chosen pages only', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    const blocks = (await blocksOf(page, lecture)).filter((b) =>
      ['uncertain', 'parse_error', 'stale'].includes(b.status),
    );
    await openExport(page);
    const note = sheet(page).getByText(/ungeprüft/);
    await expect(note).toHaveText(new RegExp(`^${blocks.length} Lesarten`));
    const { pages } = await core<{ pages: { id: string }[] }>(page, 'page.list', lecture);
    let left = blocks.length;
    for (const [i, p] of pages.entries()) {
      if (i === pages.length - 1) break;
      await thumbs(page).nth(i).click();
      left -= blocks.filter((b) => b.page === p.id).length;
      if (left === 0) await expect(note).toHaveCount(0);
      else await expect(note).toHaveText(new RegExp(`^${left === 1 ? '1 Lesart' : left} `));
    }
    // Zuerst prüfen stands in the note's line, its label flush with the button under it.
    await all(page).check();
    const line = await sheet(page).locator('.note').boundingBox();
    const check = await sheet(page).getByRole('button', { name: 'Zuerst prüfen' }).boundingBox();
    const button = await run(page).boundingBox();
    expect(check?.y ?? 0).toBeLessThan((line?.y ?? 0) + (line?.height ?? 0));
    expect((check?.x ?? 0) + (check?.width ?? 0)).toBeCloseTo(
      (button?.x ?? 0) + (button?.width ?? 0),
      0,
    );
  });

  test('one page has no “Alles exportieren” and no count', async ({ page }) => {
    await page.goto('/?mock=demo');
    await page.locator('.screen-row').first().click();
    await page.getByRole('link', { name: /^Vorlesung 2, / }).click();
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await openExport(page);
    await expect(thumbs(page)).toHaveCount(1);
    await expect(all(page)).toHaveCount(0);
    await expect(sheet(page).getByText(/von 1 Seite/)).toHaveCount(0);
  });

  /** Opens the surface while the answer about the pages comes late, everything else at once. */
  async function openWhileLoading(page: Page) {
    await openLectureToCheck(page);
    await page.evaluate(() => {
      const mock = (
        globalThis as unknown as {
          paigaresMock: { call: (op: string, args: object) => Promise<unknown> };
        }
      ).paigaresMock;
      const call = mock.call.bind(mock);
      mock.call = async (op, args) => {
        if (op === 'export.info') await new Promise((resolve) => setTimeout(resolve, 2500));
        return call(op, args);
      };
    });
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: 'Exportieren…' }).click();
    return page.locator('dialog[open]');
  }

  test('PDF exportieren, pressed while the pages load, exports once they are there', async ({
    page,
  }) => {
    const open = await openWhileLoading(page);
    await expect(open.locator('.pending')).toBeVisible();
    const file = page.waitForEvent('download');
    await open.locator('[data-action="export.run"]').click();
    expect((await file).suggestedFilename()).toBe('Theoretische Informatik, Vorlesung 8.pdf');
  });

  test('closed while it waits for the pages, it exports nothing', async ({ page }) => {
    const open = await openWhileLoading(page);
    await probe(page);
    await open.locator('[data-action="export.run"]').click();
    await page.keyboard.press('Escape');
    await expect(open).toHaveCount(0);
    // The pages have arrived by now.
    await page.waitForTimeout(3000);
    expect((await calls(page)).map((c) => c.op)).not.toContain('export.choose');
    await expect(card(page)).toHaveCount(0);
  });

  test('while the pages load, the surface has the shape it has afterwards', async ({ page }) => {
    const open = await openWhileLoading(page);
    await expect(open.getByRole('heading', { level: 2 })).toHaveText('Exportieren');
    await expect(open.locator('.pending')).toBeVisible();
    await open.evaluate((el) =>
      Promise.all(
        el.getAnimations({ subtree: true }).map((a) => a.finished.catch(() => undefined)),
      ),
    );
    const places = () =>
      open.evaluate((el) => {
        const at = (selector: string) => {
          const r = el.querySelector(selector)?.getBoundingClientRect();
          return r ? [r.left, r.top, r.right, r.bottom].map(Math.round) : null;
        };
        return {
          formats: at('.formats'),
          row: at('.all-row'),
          first: at('.grid > li'),
          button: at('[data-action="export.run"]'),
        };
      });
    const before = await places();
    expect(before.first).not.toBeNull();
    await expect(thumbs(page).first()).toBeVisible({ timeout: 10_000 });
    expect(await places()).toEqual(before);
  });

  test('page numbers stand over their sheets, so the footer never cuts them off', async ({
    page,
  }) => {
    for (const [width, height] of [
      [412, 915],
      [1280, 800],
    ] as const) {
      await page.setViewportSize({ width, height });
      await openLectureToCheck(page);
      await openExport(page);
      const foot = await sheet(page).locator('.foot').boundingBox();
      for (const thumb of (await thumbs(page).all()).slice(0, width < 600 ? 2 : 3)) {
        const number = await thumb.locator('.number').boundingBox();
        expect((number?.y ?? 9999) + (number?.height ?? 0)).toBeLessThanOrEqual(foot?.y ?? 0);
      }
    }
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

test.describe('slides (docs/api/test3.md, "Slides in exports")', () => {
  interface Mock {
    call: (op: string, args: object) => Promise<unknown>;
    demoPdf(pages: number, options?: { pad?: number }): Uint8Array;
    chooseNext(choice: { name: string; bytes: Uint8Array }): void;
  }
  /** A slide as the window handed it to the core. */
  interface Sent {
    page: number;
    width: number;
    height: number;
    bytes: number;
    /** `png` or `jpeg`, by its first bytes. */
    kind: string;
    /** The colour of its top edge: the teal band of a demo slide (demo-pdf.ts). */
    top: number[];
  }
  const toast = (page: Page) => page.locator('.toast');

  /**
   * A new lecture of `slides` demo slides (16:9), or of the pages of `pdf`, the card and the toast
   * of its import gone.
   */
  async function lectureOfSlides(page: Page, slides: number, pdf?: Uint8Array): Promise<void> {
    await newCourse(page);
    await page.evaluate(
      ([n, own]) => {
        const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
        // 9 MB: more than the first read brings (4 MiB), so the later slides need reads of their
        // own.
        mock.chooseNext({
          name: 'Folien.pdf',
          bytes: own ? new Uint8Array(own) : mock.demoPdf(n, { pad: Math.ceil(9e6 / n) }),
        });
      },
      [slides, pdf && [...pdf]] as const,
    );
    await page.locator('[data-action="insert.sheet"]').click();
    await expect(toast(page)).toContainText(`${slides} Seiten`, { timeout: 20_000 });
    await toast(page).getByRole('button', { name: 'Öffnen' }).click();
    await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');
    // What the window sends as `export.slide`, read back as pictures.
    await page.evaluate(() => {
      const w = globalThis as unknown as { paigaresMock: Mock; sentSlides: Promise<Sent>[] };
      const call = w.paigaresMock.call.bind(w.paigaresMock);
      w.sentSlides = [];
      w.paigaresMock.call = (op, args) => {
        if (op === 'export.slide') {
          const { page, payload } = args as { page: number; payload: Uint8Array<ArrayBuffer> };
          const picture = async (): Promise<Sent> => {
            if (payload.length === 0)
              return { page, width: 0, height: 0, bytes: 0, kind: '', top: [] };
            const kind = payload[0] === 0x89 ? 'png' : payload[0] === 0xff ? 'jpeg' : 'other';
            const image = await createImageBitmap(new Blob([payload], { type: `image/${kind}` }));
            const canvas = new OffscreenCanvas(1, 1);
            const ctx = canvas.getContext('2d');
            ctx?.drawImage(image, -Math.round(image.width / 2), -10);
            const top = [...(ctx?.getImageData(0, 0, 1, 1).data ?? [])].slice(0, 3);
            const { width, height } = image;
            return { page, width, height, bytes: payload.length, kind, top };
          };
          w.sentSlides.push(picture());
        }
        return call(op, args);
      };
    });
  }
  /** The browser gives no picture for these calls (from 1), as when its memory runs out. */
  const losePictures = (page: Page, calls: number[]) =>
    page.evaluate((lost) => {
      const toBlob = HTMLCanvasElement.prototype.toBlob;
      let n = 0;
      HTMLCanvasElement.prototype.toBlob = function (done, ...rest) {
        if (lost.includes(++n)) done(null);
        else toBlob.call(this, done, ...rest);
      };
    }, calls);

  const sent = (page: Page): Promise<Sent[]> =>
    page.evaluate(() =>
      Promise.all((globalThis as unknown as { sentSlides: Promise<Sent>[] }).sentSlides),
    );
  /** ⋮ › Exportieren…, Handschrift-PDF, and the button. */
  async function exportInk(page: Page): Promise<void> {
    await openExport(page);
    await sheet(page)
      .getByRole('radio', { name: /Handschrift-PDF/ })
      .check();
    await run(page).click();
  }

  test('the core gets one picture per slide, in order, 1654 pixels wide', async ({ page }) => {
    await lectureOfSlides(page, 4);
    const file = page.waitForEvent('download', { timeout: 30_000 });
    await exportInk(page);
    await file;
    await expect(toast(page)).toContainText('PDF gespeichert');
    const slides = await sent(page);
    expect(slides.map(({ page, width, height }) => [page, width, height])).toEqual(
      [1, 2, 3, 4].map((n) => [n, 1654, 930]),
    );
    for (const { top } of slides) expect(top).toEqual([46, 112, 107]);
    // The guard against slides that end the window has nothing left to remember.
    expect(await page.evaluate(() => Object.keys(localStorage))).not.toContainEqual(
      expect.stringContaining('paigares-drawing:'),
    );
  });

  test('a slide that is a photo comes as a JPEG in full width, the text slide as a PNG', async ({
    page,
  }) => {
    await lectureOfSlides(page, 2, photoPdf());
    const file = page.waitForEvent('download', { timeout: 30_000 });
    await exportInk(page);
    await file;
    await expect(toast(page)).toContainText('PDF gespeichert');
    const [text, photo] = await sent(page);
    expect(text).toMatchObject({ page: 1, width: 1654, height: 930, kind: 'png' });
    expect(text?.top).toEqual([46, 112, 107]);
    expect(photo).toMatchObject({ page: 2, width: 1654, height: 930, kind: 'jpeg' });
    expect(photo?.bytes).toBeLessThan(2 * 1024 * 1024);
    const [r = 0, g = 0, b = 0] = photo?.top ?? [];
    expect(g - r).toBeGreaterThan(40);
    expect(b - r).toBeGreaterThan(35);
  });

  test('only the slides of the chosen pages are drawn', async ({ page }) => {
    await lectureOfSlides(page, 3);
    await openExport(page);
    const last = (await thumbs(page).count()) - 1;
    await all(page).uncheck();
    await thumbs(page).nth(last).click();
    await thumbs(page)
      .nth(last - 2)
      .click();
    const file = page.waitForEvent('download', { timeout: 30_000 });
    await run(page).click();
    await file;
    expect((await sent(page)).map((s) => s.page)).toEqual([1, 3]);
  });

  test('Abbrechen in the middle stops the drawing, and the next export draws again', async ({
    page,
  }) => {
    await lectureOfSlides(page, 6);
    let downloads = 0;
    page.on('download', () => (downloads += 1));
    await probe(page, { slow: { 'export.slide': 400 } });
    await exportInk(page);
    await expect.poll(() => count(page, 'export.slide'), { timeout: 20_000 }).toBeGreaterThan(1);
    await card(page).getByRole('button', { name: 'Abbrechen' }).click();
    await expect(card(page)).toHaveCount(0);
    const drawn = await count(page, 'export.slide');
    expect(drawn).toBeLessThan(6);
    await page.waitForTimeout(1500);
    expect(await count(page, 'export.slide')).toBe(drawn);
    expect(downloads).toBe(0);
    await expect(toast(page)).toHaveCount(0);

    await setFaults(page, {});
    const file = page.waitForEvent('download', { timeout: 30_000 });
    await exportInk(page);
    await file;
    expect((await sent(page)).slice(-6).map((s) => [s.page, s.width])).toEqual(
      [1, 2, 3, 4, 5, 6].map((n) => [n, 1654]),
    );
  });

  test('a slide whose picture failed once is drawn again and is in the export', async ({
    page,
  }) => {
    await lectureOfSlides(page, 3);
    await openExport(page);
    await losePictures(page, [2]);
    const file = page.waitForEvent('download', { timeout: 30_000 });
    await run(page).click();
    await file;
    expect((await sent(page)).map((s) => [s.page, s.width])).toEqual([
      [1, 1654],
      [2, 1654],
      [3, 1654],
    ]);
    await expect(toast(page).filter({ hasText: 'fehlt im Export' })).toHaveCount(0);
  });

  test('a slide that cannot be drawn is a frame, the others come, and the result names its page', async ({
    page,
  }) => {
    await lectureOfSlides(page, 4);
    await openExport(page);
    // The browser gives no picture for the second slide, however often it is asked.
    await losePictures(page, [2, 3, 4]);
    const file = page.waitForEvent('download', { timeout: 30_000 });
    await run(page).click();
    await file;
    const slides = await sent(page);
    expect(slides.map((s) => s.page)).toEqual([1, 2, 3, 4]);
    expect(slides.map((s) => s.width)).toEqual([1654, 0, 1654, 1654]);
    const { pages } = await core<{ pages: { background?: { page: number } }[] }>(
      page,
      'page.list',
      placeOf(page),
    );
    const number = pages.findIndex((p) => p.background?.page === 2) + 1;
    await expect(toast(page)).toContainText(
      `Die Folie auf Seite ${number} fehlt im Export. Deine Handschrift ist drin.`,
    );
  });

  test('a slide whose drawing ended the window twice is left out of the export too', async ({
    page,
  }) => {
    await lectureOfSlides(page, 3);
    await openExport(page);
    // The marks two draws left that never came to an end (lib/draw-guard.ts).
    const { pages } = await core<{ pages: { background?: { blob: string; page: number } }[] }>(
      page,
      'page.list',
      placeOf(page),
    );
    const second = pages.findIndex((p) => p.background?.page === 2);
    // Not while the editor still draws the slide: the end of that draw takes the mark away.
    await page.waitForFunction((key) => {
      if (localStorage.getItem(key) !== null) return false;
      localStorage.setItem(key, `2 ${Date.now()}`);
      return true;
    }, `paigares-drawing:${pages[second]?.background?.blob}#2`);
    const file = page.waitForEvent('download', { timeout: 30_000 });
    await run(page).click();
    await file;
    expect((await sent(page)).map((s) => s.width)).toEqual([1654, 0, 1654]);
    await expect(toast(page)).toContainText(`Die Folie auf Seite ${second + 1} fehlt im Export.`);
  });

  test('no slide is drawn or handed over while the pen is down', async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium', 'pen input through CDP');
    await lectureOfSlides(page, 12);
    const cdp = await page.context().newCDPSession(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await probe(page, { slow: { 'export.slide': 400, 'blob.read': 100 } });
    const file = page.waitForEvent('download', { timeout: 40_000 });
    await exportInk(page);
    await expect(card(page)).toBeVisible();
    await expect.poll(() => count(page, 'export.slide'), { timeout: 20_000 }).toBeGreaterThan(0);
    await hold(page, cdp, stage.x + 300, stage.y + 300, 1500);
    const during = await calls(page);
    expect(during.filter((c) => c.down).map((c) => c.op)).toEqual([]);
    expect(during.filter((c) => c.op === 'export.slide').length).toBeLessThan(12);
    expect(await mutations(page)).toEqual([]);
    // After the lift the rest follows, and the export ends with every slide.
    await file;
    expect((await sent(page)).map((s) => [s.page, s.width])).toEqual(
      Array.from({ length: 12 }, (_, i) => [i + 1, 1654]),
    );
    await expect(toast(page)).toContainText('PDF gespeichert');
  });
});

test.describe('one export at a time', () => {
  // Code review of 23 December 2026: the second one said "Das hat nicht geklappt."
  test('a second export while one runs says so and keeps the surface', async ({ page }) => {
    // Slow enough that the first export still runs when the second one is started, in WebKit too.
    await openLectureToCheck(page, 'mock=export&latency=900');
    await openExport(page);
    await run(page).click();
    await expect(card(page)).toBeVisible();
    await openExport(page);
    await run(page).click();
    await expect(sheet(page).getByRole('alert')).toHaveText(
      'Es läuft schon ein Export. Warte, bis er fertig ist.',
    );
    await expect(sheet(page)).toBeVisible();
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
      // The surface fades in, and half faded in its text has no contrast yet.
      await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)));
      const { violations } = await new AxeBuilder({ page })
        .include('dialog')
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
      const serious = violations.filter((v) => v.impact === 'serious' || v.impact === 'critical');
      expect(serious.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    });
  }
});
