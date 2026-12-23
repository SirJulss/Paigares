// The PDF import (docs/screens/pdf-import.md) and "+" in the editor bar (editor.md, owner
// decision 2 of 19 December 2026) against the MockBackend: "+" › PDF… in the editor, ⋮ › PDF
// importieren… in Kurs, drops in the editor, Kurs and the Bibliothek, the drop hint, the
// progress card, the result toast, every error card, and the slides under the ink.

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import {
  calls,
  dash,
  editorReady,
  hold,
  mutations,
  newCourse,
  pagesOf,
  path,
  probe,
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
  await page.getByRole('menu').getByRole('menuitem', { name: /PDF…/ }).click();
}

const card = (page: Page) => page.locator('.card');
const toast = (page: Page) => page.locator('.toast');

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
    await expect(plus).toHaveAccessibleName('Hinzufügen');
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

  test('"+" opens a menu with PDF…; Esc closes it and returns focus; I opens it too', async ({
    page,
  }) => {
    await newCourse(page);
    const plus = page.locator('[data-action="insert.sheet"]');
    await plus.click();
    const menu = page.getByRole('menu');
    await expect(menu.getByRole('menuitem')).toHaveText([/^\s*PDF…/]);
    const { violations } = await new AxeBuilder({ page })
      .include('[role="menu"]')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    await page.keyboard.press('Escape');
    await expect(menu).toHaveCount(0);
    await expect(plus).toBeFocused();
    await page.locator('body').click({ position: { x: 5, y: 790 }, force: true });
    await page.keyboard.press('i');
    await expect(page.getByRole('menu')).toBeVisible();
  });

  test('on a phone "+" is ⋮ › Hinzufügen…, which opens the same menu', async ({
    browser,
    baseURL,
  }) => {
    const page = await browser.newPage({
      baseURL: baseURL ?? '',
      viewport: { width: 412, height: 915 },
      hasTouch: true,
      locale: 'de-DE',
    });
    await newCourse(page);
    await expect(page.locator('.bar [data-action="insert.sheet"]')).toHaveCount(0);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: /^Hinzufügen…/ }).click();
    await expect(page.getByRole('menuitem', { name: /^PDF…/ })).toBeVisible();
    await page.close();
  });
});

test.describe('importing into the editor', () => {
  test('"+" › PDF… appends the slides; Öffnen shows the first, Rückgängig takes all back', async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await newCourse(page);
    expect(await pagesOf(page)).toHaveLength(1);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten in Vorlesung 1', { timeout: 15_000 });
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
    await expect(toast(page)).toContainText('3 Seiten in Vorlesung 1', { timeout: 15_000 });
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
    await expect(page.locator('[data-action="lecture.start"]')).toBeVisible();
    await toast(page).getByRole('button', { name: 'Öffnen' }).click();
    await editorReady(page);
  });

  test('Rückgängig after a stroke on a slide takes every slide page, the first one too', async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== 'chromium', 'pen input through CDP');
    const cdp = await page.context().newCDPSession(page);
    await newCourse(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    // A newer step: a stroke on the first slide.
    await path(cdp, dash(stage.x + stage.width * 0.3, stage.y + 300));
    await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
    await toast(page).getByRole('button', { name: 'Rückgängig' }).click();
    await expect.poll(async () => (await pagesOf(page)).length).toBe(0);
    // The editor follows: no slide page is left on the screen, only the empty page.
    await expect(page.locator('[data-sheet]')).toHaveCount(1);
  });
});

test.describe('the progress card', () => {
  test('counts the pages, is a status, and Abbrechen adds nothing', async ({ page }) => {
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
    await card(page).getByRole('button', { name: 'Abbrechen' }).click();
    await expect(card(page)).toHaveCount(0);
    await page.waitForTimeout(500);
    expect(await pagesOf(page)).toHaveLength(before);
    await expect(toast(page)).toHaveCount(0);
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
    await probe(page);
    await hold(page, cdp, stage.x + stage.width * 0.3, stage.y + 300, 1200);
    expect(await mutations(page)).toEqual([]);
    expect((await calls(page)).filter((c) => c.down).map((c) => c.op)).toEqual([]);
    // The card catches up after the lift, and the import ends.
    await expect(toast(page)).toContainText('30 Seiten', { timeout: 20_000 });
  });
});

test.describe('importing in Kurs and the Bibliothek', () => {
  test('Kurs › ⋮ › PDF importieren… makes the next lecture', async ({ page }) => {
    await newCourse(page);
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('[data-action="lecture.start"]')).toBeVisible();
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menuitem', { name: /^PDF importieren…/ }).click();
    await expect(toast(page)).toContainText('12 Seiten in Vorlesung 2', { timeout: 15_000 });
    await toast(page).getByRole('button', { name: 'Öffnen' }).click();
    await editorReady(page);
    await expect(page.locator('h1#editor-title')).toHaveText('Vorlesung 2');
  });

  test('a drop in Kurs names the new lecture in its hint', async ({ page }) => {
    await newCourse(page);
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('[data-action="lecture.start"]')).toBeVisible();
    await hover(page, true);
    await expect(page.locator('.drop-hint')).toHaveText('PDF hier ablegen: neue Vorlesung');
    await hover(page, false, 1);
    await drop(page, 2);
    await expect(toast(page)).toContainText('2 Seiten in Vorlesung 2', { timeout: 15_000 });
  });

  test('a drop in the Bibliothek asks for the course; Enter takes the first', async ({ page }) => {
    await page.goto('/?mock=demo');
    await expect(page.locator('.screen-row').first()).toBeVisible();
    await drop(page, 2);
    await expect(card(page)).toContainText('In welchen Kurs?', { timeout: 10_000 });
    await expect(card(page)).toContainText('Folien.pdf, 2 Seiten');
    const list = card(page).getByRole('listbox');
    await expect(list).toBeFocused();
    await expect(list.getByRole('option').first()).toHaveAttribute('aria-selected', 'true');
    const { violations } = await new AxeBuilder({ page })
      .include('.card')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    await page.keyboard.press('Enter');
    await expect(toast(page)).toContainText(/2 Seiten in Vorlesung \d+/, { timeout: 15_000 });
  });

  test('Esc in the chooser imports nothing', async ({ page }) => {
    await page.goto('/?mock=demo');
    await expect(page.locator('.screen-row').first()).toBeVisible();
    await drop(page, 2);
    await expect(card(page)).toContainText('In welchen Kurs?', { timeout: 10_000 });
    await page.keyboard.press('Escape');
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
    ['pdf-large', 'Die PDF ist zu groß', 'Die PDF hat 600 MB, erlaubt sind 256 MB.'],
    ['pdf-savefail', 'Paigares konnte die Seiten nicht speichern.', 'Gib Speicher frei'],
  ] as const;
  for (const [scenario, heading, line] of cases) {
    test(`${scenario}: its own message, nothing added`, async ({ page }) => {
      const before = await openDemoLecture(page, scenario);
      await choosePdf(page);
      await expect(card(page)).toContainText(heading, { timeout: 15_000 });
      await expect(card(page)).toContainText(line);
      await expect(card(page)).toHaveAttribute('role', 'alert');
      if (scenario === 'pdf-savefail') {
        await expect(card(page).getByRole('button', { name: 'Erneut versuchen' })).toBeVisible();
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
      const beside = await pixels(page, stage.x, stage.y + 10, half);
      const below = await pixels(page, stage.x, stage.y + stage.height - 10, half);
      const edge = beside.indexOf('rgb(46, 112, 107)') - 1;
      expect(beside[edge]).toBe(below[edge]);
      expect(below[edge]).not.toBe(below[edge - 1]);
      expect(below[edge]).not.toBe(below[edge + 1]);
      if (browserName === 'chromium') {
        const cdp = await page.context().newCDPSession(page);
        await path(cdp, dash(stage.x + stage.width * 0.2, stage.y + 300));
        await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
      }
    });
  }
});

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
