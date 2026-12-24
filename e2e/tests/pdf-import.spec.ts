// The PDF import (docs/screens/pdf-import.md) and "+" in the editor bar (editor.md, owner
// decision 2 of 19 December 2026) against the MockBackend: "+" in the editor, ⋮ › PDF
// importieren… in Kurs, drops in the editor, Kurs and the Bibliothek, the drop hint, the
// progress card, the result toast, every error card, and the slides under the ink.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import {
  calls,
  core,
  count,
  dash,
  editorReady,
  hold,
  mutations,
  newCourse,
  pagesOf,
  path,
  placeOf,
  probe,
  saved,
  setFaults,
} from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

interface Mock {
  dropPdf(name: string, bytes: Uint8Array): string;
  demoPdf(pages: number, options?: { text?: boolean }): Uint8Array;
  hoverFiles(over: boolean, dropped?: number): void;
  chooseNext(choice: { name: string; bytes: Uint8Array } | 'cancel'): void;
}

/** Files dragged over the window, or a drag that ended there: `file_hover` from the mock. */
function hover(page: Page, over: boolean, dropped = 0): Promise<void> {
  return page.evaluate(
    ([over, dropped]) =>
      (globalThis as unknown as { paigaresMock: Mock }).paigaresMock.hoverFiles(over, dropped),
    [over, dropped] as const,
  );
}

/** Stands in for the app's native side: a PDF of `pages` slides dropped on the window. */
function drop(page: Page, pages = 3): Promise<void> {
  return page.evaluate((n) => {
    const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
    mock.dropPdf('Folien.pdf', mock.demoPdf(n));
  }, pages);
}

/** The next "Datei wählen" is cancelled. */
function cancelNextDialog(page: Page): Promise<void> {
  return page.evaluate(() =>
    (globalThis as unknown as { paigaresMock: Mock }).paigaresMock.chooseNext('cancel'),
  );
}

/** A demo lecture in a mock scenario: the first course's newest lecture. Answers its pages. */
async function openDemoLecture(page: Page, scenario: string): Promise<number> {
  await page.goto(`/?mock=${scenario}`);
  await page.locator('.screen-row').first().click();
  await page
    .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
    .first()
    .click();
  await editorReady(page);
  return (await pagesOf(page)).length;
}

async function choosePdf(page: Page): Promise<void> {
  await page.locator('[data-action="insert.sheet"]').click();
}

/** The pages of the lecture in the editor with their slides, as the core has them. */
async function slidesOf(page: Page): Promise<{ id: string; strokes: number; slide: boolean }[]> {
  const list = await core<{
    pages: { id: string; strokes: number; background?: object | null }[];
  }>(page, 'page.list', placeOf(page));
  return list.pages.map((p) => ({ id: p.id, strokes: p.strokes, slide: Boolean(p.background) }));
}

const card = (page: Page) => page.locator('.card');
const toast = (page: Page) => page.locator('.toast');
const chooser = (page: Page) => page.getByRole('dialog', { name: 'In welchen Kurs?' });

test.describe('"+" in the editor bar', () => {
  test('reads ‹ Kurs, Stift, Textmarker, Radierer, Lasso, Rückgängig, then +, Reinschrift, ⋮ at the end', async ({
    page,
  }) => {
    await newCourse(page);
    const ids = await page
      .locator('.bar[role="toolbar"] [data-action]')
      .evaluateAll((els) => els.map((el) => el.getAttribute('data-action')));
    expect(ids).toEqual([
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
    const plus = page.locator('[data-action="insert.sheet"]');
    await expect(plus).toHaveAccessibleName('PDF hinzufügen…');
    // "+" and ⋮ sit at the trailing edge: Wiederholen appearing moves neither.
    const before = await plus.boundingBox();
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    const cdp = await page
      .context()
      .newCDPSession(page)
      .catch(() => undefined);
    if (cdp) {
      await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 200));
      await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
      await page.locator('[data-action="edit.undo"]').click();
      await expect(page.locator('[data-action="edit.redo"]')).toBeVisible();
      expect((await plus.boundingBox())?.x).toBe(before?.x);
    }
  });

  // Round of 23 December 2026: a menu of one row cost a tap for every PDF.
  test('"+" and I open the file dialog directly while a PDF is the one thing to add', async ({
    page,
  }) => {
    await newCourse(page);
    await probe(page);
    const plus = page.locator('[data-action="insert.sheet"]');
    await expect(plus).not.toHaveAttribute('aria-haspopup', /./);
    await cancelNextDialog(page);
    await plus.click();
    await expect.poll(() => count(page, 'pdf.choose')).toBe(1);
    await expect(page.getByRole('menu')).toHaveCount(0);
    await cancelNextDialog(page);
    await page.keyboard.press('i');
    await expect.poll(() => count(page, 'pdf.choose')).toBe(2);
    await expect(page.getByRole('menu')).toHaveCount(0);
  });

  test('on a phone "+" is ⋮ › PDF hinzufügen…', async ({ browser, baseURL }) => {
    const page = await browser.newPage({
      baseURL: baseURL ?? '',
      viewport: { width: 412, height: 915 },
      hasTouch: true,
      locale: 'de-DE',
    });
    await newCourse(page);
    await probe(page);
    await expect(page.locator('.bar [data-action="insert.sheet"]')).toHaveCount(0);
    await page.locator('[data-action="more.open"]').click();
    await cancelNextDialog(page);
    await page.getByRole('menuitem', { name: /^PDF hinzufügen…/ }).click();
    await expect.poll(() => count(page, 'pdf.choose')).toBe(1);
    await expect(page.getByRole('menu')).toHaveCount(0);
    await page.close();
  });
});

test.describe('importing into the editor', () => {
  test('"+" appends the slides; Öffnen shows the first, Rückgängig takes all back', async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await newCourse(page);
    expect(await pagesOf(page)).toHaveLength(1);
    await choosePdf(page);
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    // The empty first page takes the first slide; eleven more follow.
    await expect.poll(async () => (await pagesOf(page)).length).toBe(12);
    await expect(card(page)).toHaveCount(0);
    await toast(page).getByRole('button', { name: 'Rückgängig' }).click();
    await expect.poll(async () => (await pagesOf(page)).length).toBe(1);
    expect(errors).toEqual([]);
  });

  test('a cancelled file dialog changes nothing and returns focus to "+"', async ({ page }) => {
    await newCourse(page);
    await cancelNextDialog(page);
    await choosePdf(page);
    await expect(page.locator('[data-action="insert.sheet"]')).toBeFocused();
    await expect(card(page)).toHaveCount(0);
    expect(await pagesOf(page)).toHaveLength(1);
  });

  test('Mod+O picks a PDF too', async ({ page }) => {
    await newCourse(page);
    await page.keyboard.press('Control+o');
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
  });

  test('a PDF dropped on the editor goes after the last page; the hint names the lecture', async ({
    page,
  }) => {
    await newCourse(page);
    await hover(page, true);
    const hint = page.locator('.drop-hint');
    await expect(hint).toHaveText('PDF hier ablegen: in Vorlesung 1');
    await hover(page, false, 1);
    await expect(hint).toHaveCount(0);
    await drop(page, 3);
    await expect(toast(page)).toContainText(/3 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    await expect.poll(async () => (await pagesOf(page)).length).toBe(3);
  });

  test('several files at once add nothing and say one at a time', async ({ page }) => {
    await newCourse(page);
    await hover(page, false, 2);
    await expect(card(page)).toContainText('Lege eine PDF nach der anderen ab.');
    await expect(card(page)).toHaveAttribute('role', 'alert');
    await card(page).getByRole('button', { name: 'Schließen' }).click();
    await expect(card(page)).toHaveCount(0);
    expect(await pagesOf(page)).toHaveLength(1);
  });

  test('a deck without text says that search finds nothing in it', async ({ page }) => {
    await openDemoLecture(page, 'pdf-notext');
    await choosePdf(page);
    await expect(toast(page)).toContainText('Die PDF enthält keinen Text.', { timeout: 15_000 });
  });
});

// Review of 20 December 2026: these four failed before their fix.
test.describe('after the review', () => {
  test('a read of the file that fails ends in the unreadable card, not a card that waits', async ({
    page,
  }) => {
    await newCourse(page);
    await probe(page);
    await setFaults(page, { refuse: ['pdf.read'] });
    await choosePdf(page);
    await expect(card(page)).toContainText('Paigares kann diese PDF nicht lesen.', {
      timeout: 10_000,
    });
    // The import is over: the next one starts.
    await setFaults(page, {});
    await card(page).getByRole('button', { name: 'Schließen' }).click();
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
  });

  test('Öffnen opens the lecture also after the editor was left', async ({ page }) => {
    await newCourse(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('.newest .caption .title')).toBeVisible();
    await toast(page).getByRole('button', { name: 'Öffnen' }).click();
    await editorReady(page);
  });

  // Review of PR 100, finding 2: this test used to ask for the opposite, that the page the
  // person wrote on goes to the trash with the slides.
  test('Rückgängig after a stroke on a slide keeps the page written on, without its slide', async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== 'chromium', 'pen input through CDP');
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const [own] = await pagesOf(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    // A newer step: a stroke on the first slide, which sits on the lecture's own first page.
    await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 300));
    await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
    await probe(page);
    await toast(page).getByRole('button', { name: 'Rückgängig' }).click();
    // The eleven empty slide pages go; the page with the stroke stays and loses the slide.
    await expect.poll(() => slidesOf(page)).toEqual([{ id: own?.id, strokes: 1, slide: false }]);
    expect(await count(page, 'page.trash')).toBe(0);
    expect(await count(page, 'section.trash')).toBe(0);
    // The editor follows: the slide is gone from the paper, the stroke is not.
    await expect
      .poll(() => pixel(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 10_000 })
      .not.toBe('rgb(46, 112, 107)');
    // One step: Rückgängig in the bar brings the slides back behind the stroke.
    await page.locator('[data-action="edit.undo"]').click();
    await expect.poll(async () => (await slidesOf(page)).filter((p) => p.slide).length).toBe(12);
    expect((await slidesOf(page))[0]).toEqual({ id: own?.id, strokes: 1, slide: true });
  });

  // Review of PR 100, finding 18.
  test('the same PDF again says that it is there already, and offers no Rückgängig', async ({
    page,
  }) => {
    await newCourse(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    await choosePdf(page);
    await expect(toast(page)).toContainText('Diese PDF ist schon in Vorlesung 1.', {
      timeout: 15_000,
    });
    await expect(toast(page)).not.toContainText('12 Seiten');
    await expect(toast(page).getByRole('button', { name: 'Rückgängig' })).toHaveCount(0);
    await expect(toast(page).getByRole('button', { name: 'Öffnen' })).toBeVisible();
    expect(await pagesOf(page)).toHaveLength(12);
  });
});

/** Waits until the UI has called `op` (the probe is installed). */
async function called(page: Page, op: string): Promise<void> {
  await expect.poll(() => count(page, op), { timeout: 15_000 }).toBeGreaterThan(0);
}

test.describe('writing while a PDF is saved', () => {
  test.beforeEach(({ browserName }) => {
    test.skip(browserName !== 'chromium', 'pen input through CDP');
  });

  // Review of PR 100, finding 1 (P0): the save queue was held for the whole copy of the file.
  // With the copy at 5 s, four strokes written meanwhile reached the core only after it.
  test('strokes reach the core while the file is copied, and keep their page', async ({ page }) => {
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const [own] = await pagesOf(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    // A large file on a slow disk: the copy takes 5 s, however it is asked for.
    await probe(page, { slow: { 'pdf.store': 5000, 'pdf.import': 5000 } });
    await choosePdf(page);
    await expect(card(page)).toContainText('Seite 12 von 12', { timeout: 15_000 });
    await page.waitForTimeout(300);
    const started = Date.now();
    for (let i = 0; i < 4; i++) {
      await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 200 + i * 40));
    }
    // Saved while the copy runs, long before it ends.
    await expect.poll(() => saved(page), { timeout: 2500 }).toEqual([4]);
    expect(Date.now() - started).toBeLessThan(4000);
    expect(await count(page, 'ink.add')).toBe(4);
    await expect(card(page)).toBeVisible();
    // The import ends; the page written on meanwhile took no slide, the slides follow it.
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 20_000 });
    const pages = await slidesOf(page);
    expect(pages).toHaveLength(13);
    expect(pages[0]).toEqual({ id: own?.id, strokes: 4, slide: false });
    expect(pages.slice(1).every((p) => p.slide && p.strokes === 0)).toBe(true);
    // The page in view is still the one written on: no slide was laid behind its strokes.
    expect(await pixel(page, stage.x + stage.width / 2, stage.y + 10)).not.toBe(
      'rgb(46, 112, 107)',
    );
  });

  // Review of PR 100, finding 2: Abbrechen while the file was saved put the person's own
  // page in the trash, with the strokes written meanwhile (12 `page.trash`, no page left).
  test('Abbrechen while the file is copied adds nothing and trashes nothing', async ({ page }) => {
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const [own] = await pagesOf(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await probe(page, { slow: { 'pdf.store': 3000, 'pdf.import': 3000 } });
    await choosePdf(page);
    await expect(card(page)).toContainText('Seite 12 von 12', { timeout: 15_000 });
    await page.waitForTimeout(300);
    for (let i = 0; i < 2; i++) {
      await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 200 + i * 40));
    }
    await card(page).getByRole('button', { name: 'Abbrechen' }).click();
    await expect(card(page)).toHaveCount(0);
    // Long enough for the copy to end, and for anything that would follow it.
    await page.waitForTimeout(4000);
    expect(await slidesOf(page)).toEqual([{ id: own?.id, strokes: 2, slide: false }]);
    expect(await count(page, 'page.trash')).toBe(0);
    expect(await count(page, 'section.trash')).toBe(0);
    expect(await count(page, 'pdf.remove')).toBe(0);
    await expect(toast(page)).toHaveCount(0);
  });

  // Review of PR 100, finding 9: the cancel was looked at only between two answers, so a read
  // that never answered kept the import running, and no other import started until a restart.
  test('Abbrechen ends an import whose file read hangs, and the next import works', async ({
    page,
  }) => {
    await newCourse(page);
    await probe(page, { slow: { 'pdf.read': 600_000 } });
    await choosePdf(page);
    await called(page, 'pdf.read');
    await expect(card(page)).toContainText('PDF wird geöffnet');
    await card(page).getByRole('button', { name: 'Abbrechen' }).click();
    await expect(card(page)).toHaveCount(0);
    await setFaults(page, {});
    await choosePdf(page);
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    expect(await pagesOf(page)).toHaveLength(12);
  });

  // Review of PR 100, finding 6: the editor the import started in was gone and the one that
  // showed the lecture was never told (a blank lecture), and Öffnen did nothing.
  test('an import that ends after the lecture was left and opened again shows there, and Öffnen goes to its first page', async ({
    page,
  }) => {
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    // A stroke first, so the slides start on the second page.
    await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 200));
    await expect.poll(() => saved(page)).toEqual([1]);
    const { course, section } = placeOf(page);
    await probe(page, { slow: { 'pdf.store': 2500 } });
    await choosePdf(page);
    await called(page, 'pdf.store');
    // Leave for the course and come back while the file is copied.
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('[data-action="lecture.continue"]')).toBeVisible();
    await page.goto(`/#/course/${course}/lecture/${section}`);
    await editorReady(page);
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    // The editor that shows the lecture now has the slides: the paper grew by twelve pages
    // (the page written on, the twelve slides, and the empty page after the last one).
    await expect(page.locator('[data-sheet]')).toHaveCount(14, { timeout: 10_000 });
    // The view is on the page written on; the first slide is the page after it.
    expect(await pixel(page, stage.x + stage.width / 2, stage.y + 10)).not.toBe(
      'rgb(46, 112, 107)',
    );
    await toast(page).getByRole('button', { name: 'Öffnen' }).click();
    // The first slide's teal band is at the top of the view.
    await expect
      .poll(() => pixel(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 10_000 })
      .toBe('rgb(46, 112, 107)');
  });
});

test.describe('the progress card', () => {
  test('counts the pages, is a status, and Abbrechen while it reads adds nothing', async ({
    page,
  }) => {
    const before = await openDemoLecture(page, 'pdf');
    await choosePdf(page);
    await expect(card(page)).toContainText('Folien_VL3.pdf');
    await expect(card(page)).toContainText(/Seite \d+ von 30/, { timeout: 10_000 });
    await expect(card(page).getByRole('status')).toBeAttached();
    const { violations } = await new AxeBuilder({ page })
      .include('.card')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    await probe(page);
    await card(page).getByRole('button', { name: 'Abbrechen' }).click();
    await expect(card(page)).toHaveCount(0);
    await page.waitForTimeout(500);
    expect(await pagesOf(page)).toHaveLength(before);
    await expect(toast(page)).toHaveCount(0);
    // Nothing was stored, written or taken back. Abbrechen while the file is saved:
    // 'writing while a PDF is saved'.
    const after = (await calls(page)).map((c) => c.op);
    expect(after.filter((op) => /^(pdf\.(store|import|remove)|page\.trash)$/.test(op))).toEqual([]);
  });

  test('does not change while the pen is down, and the stroke is saved', async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== 'chromium', 'pen input through CDP');
    const cdp = await page.context().newCDPSession(page);
    await openDemoLecture(page, 'pdf');
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await choosePdf(page);
    await expect(card(page)).toContainText(/Seite \d+ von 30/, { timeout: 10_000 });
    const inked = async () => (await saved(page)).reduce((sum, n) => sum + n, 0);
    const before = await inked();
    await probe(page);
    await hold(page, cdp, stage.x + stage.width * 0.3, stage.y + 300, 1200);
    expect(await mutations(page)).toEqual([]);
    expect((await calls(page)).filter((c) => c.down).map((c) => c.op)).toEqual([]);
    // The stroke is in the core, sent at its lift.
    await expect.poll(inked, { timeout: 5000 }).toBe(before + 1);
    expect((await calls(page)).filter((c) => c.op === 'ink.add')).toHaveLength(1);
    // The card catches up after the lift, and the import ends.
    await expect(toast(page)).toContainText('30 Seiten', { timeout: 20_000 });
    expect(await inked()).toBe(before + 1);
  });
});

/** Holds the answers of `op` back by `ms` from now on, so a job runs long enough to look at. */
function slow(page: Page, op: string, ms: number): Promise<void> {
  return page.evaluate(
    ([op, ms]) => {
      const mock = (
        globalThis as unknown as {
          paigaresMock: { call: (name: string, args: unknown) => Promise<unknown> };
        }
      ).paigaresMock;
      const call = mock.call.bind(mock);
      mock.call = async (name, args) => {
        if (name === op) await new Promise((resolve) => setTimeout(resolve, ms));
        return call(name, args);
      };
    },
    [op, ms] as const,
  );
}

// Design round of 23 December 2026: a second PDF during an import was swallowed without a word,
// while the drop label still invited it.
test.describe('a second PDF while one is imported', () => {
  test('“+” and a drop say that another import runs, and the label does not invite', async ({
    page,
  }) => {
    const before = await openDemoLecture(page, 'demo');
    await slow(page, 'pdf.import', 4000);
    await choosePdf(page);
    await expect(card(page)).toContainText('Seite 12 von 12', { timeout: 10_000 });

    await choosePdf(page);
    await expect(toast(page)).toContainText('Ein anderer Import läuft noch.');
    await expect(toast(page)).toContainText('Versuche es gleich noch einmal.');
    await toast(page).getByRole('button', { name: 'Schließen' }).click();
    await expect(toast(page)).toHaveCount(0);

    await hover(page, true);
    const hint = page.locator('.drop-hint');
    await expect(hint).toHaveText('Ein anderer Import läuft noch.');
    expect(await hint.evaluate((el) => getComputedStyle(el).boxShadow)).toBe('none');
    await hover(page, false, 1);
    await drop(page, 2);
    await expect(toast(page)).toContainText('Ein anderer Import läuft noch.');

    // The first import goes on and ends; the second PDF added nothing.
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    expect(await pagesOf(page)).toHaveLength(before + 12);
  });
});

// Code review of 23 December 2026: the export's card lay over the import's.
test.describe('the notices at the bottom edge', () => {
  for (const [width, height] of [
    [1280, 800],
    [1920, 1080],
    [412, 915],
  ] as const) {
    test(`the import, the export and a toast stand apart (${width} px)`, async ({ page }) => {
      await openDemoLecture(page, 'export');
      await slow(page, 'pdf.import', 6000);
      await choosePdf(page);
      await expect(card(page)).toContainText('Seite 12 von 12', { timeout: 10_000 });
      await page.keyboard.press('Control+Shift+E');
      await page.locator('dialog[open] [data-action="export.run"]').click();
      await expect(card(page)).toHaveCount(2);
      await choosePdf(page);
      await expect(toast(page)).toBeVisible();
      await page.setViewportSize({ width, height });
      const boxes = await page.locator('.card, .toast').evaluateAll((els) =>
        els.map((el) => {
          const r = el.getBoundingClientRect();
          return { left: r.left, right: r.right, top: r.top, bottom: r.bottom };
        }),
      );
      expect(boxes).toHaveLength(3);
      for (const [i, a] of boxes.entries()) {
        expect(a.top).toBeGreaterThanOrEqual(0);
        expect(a.bottom).toBeLessThanOrEqual(height);
        for (const b of boxes.slice(i + 1)) {
          const apart =
            a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top;
          expect(apart, JSON.stringify([a, b])).toBe(true);
        }
      }
      // Abbrechen of the import is reached, and stops it.
      const first = page.getByRole('group', { name: 'PDF-Import' });
      await first.getByRole('button', { name: 'Abbrechen' }).click();
      await expect(first).toHaveCount(0, { timeout: 10_000 });
    });
  }

  // Both stand above the editor's bar: the card covered most of ⋮, also "Hinzufügen…".
  test('on a phone the card of a running import steps back while a menu is open', async ({
    page,
  }) => {
    await openDemoLecture(page, 'demo');
    await slow(page, 'pdf.import', 6000);
    await choosePdf(page);
    await expect(card(page)).toContainText('Seite 12 von 12', { timeout: 10_000 });
    await page.setViewportSize({ width: 412, height: 915 });
    await page.locator('[data-action="more.open"]').click();
    const menu = page.getByRole('menu');
    await expect(menu).toBeVisible();
    const covered = await menu.getByRole('menuitem').evaluateAll((items) =>
      items
        .filter((item) => {
          const r = item.getBoundingClientRect();
          return !item.contains(
            document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2),
          );
        })
        .map((item) => item.textContent.trim()),
    );
    expect(covered).toEqual([]);
    await page.getByRole('menuitem', { name: /^PDF hinzufügen…/ }).click();
    await expect(toast(page)).toContainText('Ein anderer Import läuft noch.');
    await expect(card(page)).toBeVisible();
  });

  test('a toast with actions gives its text the whole width on a phone', async ({ page }) => {
    await page.setViewportSize({ width: 412, height: 915 });
    await page.goto('/?mock=demo');
    await page.locator('.screen-row').first().click();
    await expect(page.locator('.newest .caption .title')).toBeVisible();
    await drop(page, 12);
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    const text = await toast(page).locator('p').boundingBox();
    const box = await toast(page).boundingBox();
    const open = await toast(page).getByRole('button', { name: 'Öffnen' }).boundingBox();
    expect(text?.width ?? 0).toBeGreaterThanOrEqual((box?.width ?? 0) - 24);
    expect(open?.y ?? 0).toBeGreaterThanOrEqual((text?.y ?? 0) + (text?.height ?? 0) - 1);
  });
});

test.describe('importing in Kurs and the Bibliothek', () => {
  test('Kurs › ⋮ › PDF importieren… makes the next lecture', async ({ page }) => {
    await newCourse(page);
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('.newest .caption .title')).toBeVisible();
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: /^PDF importieren…/ }).click();
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    await toast(page).getByRole('button', { name: 'Öffnen' }).click();
    await editorReady(page);
    await expect(page.locator('h1#editor-title')).toHaveText('Vorlesung 2');
  });

  test('a drop in Kurs names the new lecture in its hint', async ({ page }) => {
    await newCourse(page);
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('.newest .caption .title')).toBeVisible();
    await hover(page, true);
    await expect(page.locator('.drop-hint')).toHaveText('PDF hier ablegen: neue Vorlesung');
    await hover(page, false, 1);
    await drop(page, 2);
    await expect(toast(page)).toContainText(/2 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    await expect(page.locator('.newest .caption .title')).toHaveText('Vorlesung 2');
  });

  test('a drop in the Bibliothek asks for the course; the keys pick one', async ({ page }) => {
    await page.goto('/?mock=demo');
    await expect(page.locator('.screen-row').first()).toBeVisible();
    await drop(page, 2);
    await expect(chooser(page)).toBeVisible({ timeout: 10_000 });
    await expect(chooser(page)).toContainText('Folien.pdf, 2 Seiten');
    const list = chooser(page).getByRole('listbox');
    await expect(list).toBeFocused();
    // Nothing looks chosen before a key is pressed, and Enter alone picks nothing.
    await expect(list.locator('[aria-selected="true"]')).toHaveCount(0);
    await page.keyboard.press('Enter');
    await expect(chooser(page)).toBeVisible();
    await page.keyboard.press('ArrowDown');
    await expect(list.getByRole('option').first()).toHaveAttribute('aria-selected', 'true');
    const { violations } = await new AxeBuilder({ page })
      .include('.chooser')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    await page.keyboard.press('Enter');
    await expect(toast(page)).toContainText(/2 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
  });

  // Code review of 23 December 2026: the active course was out of view, and after Enter the
  // focus fell to the document.
  test('the course the keys stand on is in view, and focus goes on to it', async ({ page }) => {
    // Low enough that the list scrolls.
    await page.setViewportSize({ width: 1280, height: 480 });
    await page.goto('/?mock=demo');
    await expect(page.locator('.screen-row').first()).toBeVisible();
    await drop(page, 2);
    const options = chooser(page).getByRole('option');
    await expect(options.first()).toBeVisible({ timeout: 10_000 });
    const list = chooser(page).getByRole('listbox');
    expect(await list.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    await page.keyboard.press('End');
    const inside = () =>
      list.evaluate((el) => {
        const row = el.querySelector('[aria-selected="true"]')?.getBoundingClientRect();
        const box = el.getBoundingClientRect();
        return row !== undefined && row.top >= box.top - 1 && row.bottom <= box.bottom + 1;
      });
    await expect.poll(inside).toBe(true);
    const name = (await options.last().textContent())?.trim() ?? '';
    await page.keyboard.press('Enter');
    await expect(chooser(page)).toHaveCount(0);
    await expect(page.locator('.screen-row').filter({ hasText: name })).toBeFocused();
  });

  test('the chooser shows all courses, in the middle; too many end in a cut row', async ({
    page,
  }) => {
    await page.goto('/?mock=demo');
    await expect(page.locator('.screen-row').first()).toBeVisible();
    await drop(page, 2);
    const list = chooser(page).getByRole('listbox');
    await expect(list).toBeVisible({ timeout: 10_000 });
    expect(await list.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(0);
    const box = await chooser(page).boundingBox();
    if (!box) throw new Error('no chooser');
    expect(Math.abs(box.x + box.width / 2 - 640)).toBeLessThanOrEqual(1);
    expect(Math.abs(box.y + box.height / 2 - 400)).toBeLessThanOrEqual(1);
    // A low window: the last row that shows is cut in half.
    await page.setViewportSize({ width: 1280, height: 500 });
    const shown = await list.evaluate((el) => {
      const row = el.querySelector('li')?.getBoundingClientRect().height ?? 1;
      return { rows: el.clientHeight / row, scrolls: el.scrollHeight > el.clientHeight };
    });
    expect(shown.scrolls).toBe(true);
    expect(Math.abs((shown.rows % 1) - 0.5)).toBeLessThanOrEqual(0.1);
  });

  // Round of 23 December 2026, loop 2: the library behind the card took the presses.
  test('the library behind the chooser is dimmed and takes no press', async ({ page }) => {
    await page.goto('/?mock=demo');
    await expect(page.locator('.screen-row').first()).toBeVisible();
    await drop(page, 2);
    await expect(chooser(page)).toBeVisible({ timeout: 10_000 });
    const row = await page.locator('.screen-row').first().boundingBox();
    if (!row) throw new Error('no course row');
    await page.mouse.click(row.x + 8, row.y + row.height / 2);
    await expect(chooser(page)).toBeVisible();
    await expect(page.getByRole('heading', { level: 1, name: 'Kurse' })).toHaveCount(1);
  });

  test('Esc in the chooser imports nothing', async ({ page }) => {
    await page.goto('/?mock=demo');
    await expect(page.locator('.screen-row').first()).toBeVisible();
    await drop(page, 2);
    await expect(chooser(page)).toBeVisible({ timeout: 10_000 });
    await page.keyboard.press('Escape');
    await expect(chooser(page)).toHaveCount(0);
    await expect(card(page)).toHaveCount(0);
    await expect(toast(page)).toHaveCount(0);
  });

  test('Einstellungen takes no drop', async ({ page }) => {
    await page.goto('/?mock=demo#/settings');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Einstellungen');
    await hover(page, true);
    await drop(page, 2);
    await page.waitForTimeout(500);
    await expect(page.locator('.drop-hint')).toHaveCount(0);
    await expect(card(page)).toHaveCount(0);
  });
});

test.describe('error cards', () => {
  const cases = [
    ['pdf-notpdf', 'Das ist keine PDF.', 'Paigares importiert hier nur PDFs.'],
    ['pdf-corrupt', 'Paigares kann diese PDF nicht lesen.', 'Öffne sie in einem PDF-Programm'],
    ['pdf-encrypted', 'Die PDF ist mit einem Passwort geschützt.', 'Entferne den Schutz'],
    ['pdf-large', 'Die PDF ist zu groß.', 'Die PDF hat 600 MB, erlaubt sind 256 MB.'],
    ['pdf-savefail', 'Paigares konnte die Seiten nicht speichern.', 'Gib Speicher frei'],
  ] as const;
  for (const [scenario, heading, line] of cases) {
    test(`${scenario}: its own message, nothing added`, async ({ page }) => {
      const before = await openDemoLecture(page, scenario);
      await probe(page);
      await choosePdf(page);
      await expect(card(page)).toContainText(heading, { timeout: 15_000 });
      await expect(card(page)).toContainText(line);
      await expect(card(page)).toHaveAttribute('role', 'alert');
      if (scenario === 'pdf-savefail') {
        await expect(card(page).getByRole('button', { name: 'Erneut versuchen' })).toBeVisible();
      } else {
        // Only another file helps. A cancelled dialog leaves the message where it is.
        const asked = await count(page, 'pdf.choose');
        await cancelNextDialog(page);
        await card(page).getByRole('button', { name: 'PDF wählen…' }).click();
        await expect.poll(() => count(page, 'pdf.choose')).toBe(asked + 1);
        await expect(card(page)).toContainText(heading);
      }
      const { violations } = await new AxeBuilder({ page })
        .include('.card')
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
      expect(violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
      expect(await pagesOf(page)).toHaveLength(before);
      // Tab reaches the card's buttons; Esc there closes it.
      await card(page).getByRole('button', { name: 'Schließen' }).focus();
      await page.keyboard.press('Escape');
      await expect(card(page)).toHaveCount(0);
    });
  }
});

test.describe('slides under the ink', () => {
  for (const scheme of ['light', 'dark'] as const) {
    test(`a slide shows on light paper in the ${scheme} theme, with ink over it`, async ({
      page,
      browserName,
    }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await newCourse(page);
      await choosePdf(page);
      await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
      // The slide's teal band at the top of the first page, painted by pdf.js into the tiles.
      const stage = await page.locator('.stage').boundingBox();
      if (!stage) throw new Error('no stage');
      await expect
        .poll(() => pixel(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 10_000 })
        .toBe('rgb(46, 112, 107)');
      // The page's outline runs around the slide, too: beside the band as beside the paper that
      // the slide leaves free at the bottom of the page.
      const half = Math.floor(stage.width / 2);
      // The foot of the page may be painted a moment after its head.
      await expect(async () => {
        const beside = await pixels(page, stage.x, stage.y + 10, half);
        const below = await pixels(page, stage.x, stage.y + stage.height - 10, half);
        // Found at the foot, where only the desk, the outline and the light paper lie side by
        // side: WebKit now and then leaves a column between the outline and the band.
        const edge = below.indexOf('rgb(255, 253, 248)') - 1;
        const near = (row: string[]) => row.slice(Math.max(0, edge - 2), edge + 4).join(' ');
        const seen = `beside the band: ${near(beside)}; at the foot: ${near(below)}`;
        expect(edge, seen).toBeGreaterThan(0);
        expect(below[edge], seen).not.toBe(below[edge - 1]);
        expect(beside[edge], seen).toBe(below[edge]);
        expect(beside.slice(edge + 1, edge + 4), seen).toContain('rgb(46, 112, 107)');
      }).toPass({ timeout: 10_000 });
      if (browserName === 'chromium') {
        const cdp = await page.context().newCDPSession(page);
        // Where the stroke will lie, on the slide: the slide's light body before, with dark
        // ink in it after.
        const around = { x: stage.x + stage.width * 0.2 + 20, y: stage.y + 292, size: 20 };
        expect(await darkest(page, around)).toBeGreaterThan(600);
        await path(cdp, dash(stage.x + stage.width * 0.2, stage.y + 300));
        await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
        // The ink is over the slide, and stays there once the tiles are painted again: a
        // slide painted over the ink would show only the slide here. Slide pages take the
        // light ink set in both themes, so the ink is dark.
        await expect.poll(() => darkest(page, around), { timeout: 10_000 }).toBeLessThan(330);
        await page.waitForTimeout(1000);
        expect(await darkest(page, around)).toBeLessThan(330);
      }
    });
  }
});

// Review of PR 100, finding 11: pdf.js's modern build calls `Map.getOrInsertComputed` and its
// kin, which the webviews of the app do not have (WebKitGTK 2.4x, Safari 16, Chrome 111). There
// every PDF failed with "Paigares kann diese PDF nicht lesen."
test.describe('a webview without the newest JavaScript', () => {
  test('opens a PDF and draws its slides', async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium', 'the worker is wrapped through a blob module');
    await page.addInitScript(() => {
      // Takes the methods away, here and in every worker (pdf.js parses and draws in workers).
      const strip =
        'for (const C of [Map, WeakMap]) for (const name of ["getOrInsertComputed", "getOrInsert"]) delete C.prototype[name];';
      new Function(strip)();
      const module = (source: string) =>
        URL.createObjectURL(new Blob([source], { type: 'text/javascript' }));
      const Real = Worker;
      globalThis.Worker = class extends Real {
        constructor(url: string | URL, options?: WorkerOptions) {
          const real = JSON.stringify(new URL(url, location.href).href);
          // Imports run in order: first the module that strips, then the real worker.
          super(module(`import ${JSON.stringify(module(strip))};\nimport ${real};`), options);
        }
      };
    });
    await newCourse(page);
    expect(await page.evaluate(() => 'getOrInsertComputed' in Map.prototype)).toBe(false);
    await choosePdf(page);
    await expect(toast(page)).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await expect
      .poll(() => pixel(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 10_000 })
      .toBe('rgb(46, 112, 107)');
  });
});

/** The darkest pixel of a square of the screen: the sum of its red, green and blue. */
async function darkest(
  page: Page,
  square: { x: number; y: number; size: number },
): Promise<number> {
  const clip = { x: square.x, y: square.y, width: square.size, height: square.size };
  const png = await page.screenshot({ clip });
  return page.evaluate(
    async (bytes) => {
      const image = await createImageBitmap(
        new Blob([new Uint8Array(bytes)], { type: 'image/png' }),
      );
      const canvas = new OffscreenCanvas(image.width, image.height);
      const ctx = canvas.getContext('2d');
      if (!ctx) return -1;
      ctx.drawImage(image, 0, 0);
      const data = ctx.getImageData(0, 0, image.width, image.height).data;
      let least = 765;
      for (let i = 0; i < data.length; i += 4) {
        least = Math.min(least, (data[i] ?? 0) + (data[i + 1] ?? 0) + (data[i + 2] ?? 0));
      }
      return least;
    },
    [...png],
  );
}

/** The colour of one screen pixel, from a screenshot of it. */
async function pixel(page: Page, x: number, y: number): Promise<string> {
  return (await pixels(page, x, y, 1))[0] ?? '';
}

/** The colours of `width` screen pixels in a row, from a screenshot of them. */
async function pixels(page: Page, x: number, y: number, width: number): Promise<string[]> {
  const png = await page.screenshot({ clip: { x, y, width, height: 1 } });
  return page.evaluate(
    async (bytes) => {
      const blob = new Blob([new Uint8Array(bytes)], { type: 'image/png' });
      const image = await createImageBitmap(blob);
      const canvas = new OffscreenCanvas(image.width, 1);
      const ctx = canvas.getContext('2d');
      if (!ctx) return [];
      ctx.drawImage(image, 0, 0);
      const { data } = ctx.getImageData(0, 0, image.width, 1);
      return Array.from(
        { length: image.width },
        (_, i) => `rgb(${data[4 * i]}, ${data[4 * i + 1]}, ${data[4 * i + 2]})`,
      );
    },
    [...png],
  );
}
