// The Reinschrift panel against the MockBackend (docs/screens/latex-panel.md, acceptance
// criteria 1 to 13, and the states of its table). The demo's lecture to check has seven
// uncertain readings, three of them the same wrong one (docs/api/test3.md §6).

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import {
  calls,
  core,
  dash,
  editorReady,
  edgeInThemes,
  hold,
  mockOf,
  mutations,
  path,
  probe,
} from './editor-probe';
import { blocksOf, openLectureToCheck, openPanel, panelOf, toCheckOf } from './typeset-probe';

/** The WebView of the Android app, as its user agent names it. */
const ANDROID =
  'Mozilla/5.0 (Linux; Android 16; Tablet) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 ' +
  'Chrome/143.0.0.0 Safari/537.36';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

interface Mock {
  call(op: string, args: object): Promise<unknown>;
  dropPdf(name: string, bytes: Uint8Array): string;
  demoPdf(pages: number): Uint8Array;
}

/** From now on the core answers `op` with `value`. */
function answer(page: Page, op: string, value: unknown): Promise<void> {
  return page.evaluate(
    ({ mock, op, value }) => {
      const api = (globalThis as unknown as Record<string, Mock | undefined>)[mock];
      if (!api) throw new Error('no mock');
      const call = api.call.bind(api);
      api.call = (name, args) => (name === op ? Promise.resolve(value) : call(name, args));
    },
    { mock: mockOf, op, value },
  );
}

const typesetButton = (page: Page) => page.locator('[data-action="view.typeset"]');
/** "7 Lesarten prüfen" in the panel's header; while checking, the way back. */
const checkEntry = (page: Page) => panelOf(page).locator('[data-action="typeset.check"]');
const firstBlock = (page: Page) => panelOf(page).locator('button[data-block]').first();

/** The panel's box once it has slid in. */
async function settledBox(page: Page) {
  await panelOf(page).evaluate((el) =>
    Promise.all(el.getAnimations().map((a) => a.finished.catch(() => undefined))),
  );
  return panelOf(page).boundingBox();
}

/**
 * Opens the check list and expands an entry: the first is the lowest confidence, the misreading
 * three blocks share; the others stand for one block each.
 */
async function toCheckAt(page: Page, n: number) {
  await checkEntry(page).click();
  await panelOf(page).locator('button[data-block]').nth(n).click();
  return panelOf(page).locator('li.expanded');
}
const firstToCheck = (page: Page) => toCheckAt(page, 0);

/** The entries of the check list, open and closed. */
const entriesOf = (page: Page) => panelOf(page).locator('ul.blocks > li');
/** After a decision the check list goes on, and for 600 ms it takes no tap. */
const listTakesTaps = (page: Page) => page.waitForTimeout(700);

/** Expands the first of the shared misreadings (an epsilon read as a three) in the document. */
async function sharedInDocument(page: Page) {
  const same = panelOf(page).locator('li[data-status="uncertain"]', { hasText: '3)' }).first();
  await same.locator('button[data-block]').click();
  return panelOf(page).locator('li.expanded');
}

/** Counts what the panel's live region says from now on, one by one. */
function listenTo(page: Page): Promise<void> {
  return panelOf(page)
    .locator('[aria-live="polite"]')
    .evaluate((region) => {
      const said: string[] = [];
      (globalThis as unknown as { said: string[] }).said = said;
      new MutationObserver((records) => {
        for (const node of records.flatMap((x) => [...x.addedNodes])) {
          const text = node.textContent?.trim();
          if (text) said.push(text);
        }
      }).observe(region, { childList: true, subtree: true, characterData: true });
    });
}
const heard = (page: Page) =>
  page.evaluate(() => (globalThis as unknown as { said: string[] }).said);

test.describe('opening and closing (criteria 1, 2)', () => {
  test('V slides the panel in beside the page, 40 % wide; Vollbild, Esc, F and Σ', async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await openLectureToCheck(page);
    // Closed until the student opens it: the page keeps its whole width.
    await expect(panelOf(page)).toHaveCount(0);
    await expect(typesetButton(page)).toHaveAttribute('aria-pressed', 'false');
    const before = await page.locator('.stage').boundingBox();

    await openPanel(page);
    await expect(typesetButton(page)).toHaveAttribute('aria-pressed', 'true');
    const panel = await settledBox(page);
    const stage = await page.locator('.stage').boundingBox();
    expect(panel?.width).toBeGreaterThanOrEqual(360);
    expect(Math.abs((panel?.width ?? 0) - 1280 * 0.4)).toBeLessThan(4);
    // Beside the page, not over it: the page column ends where the panel starts.
    expect((stage?.x ?? 0) + (stage?.width ?? 0)).toBeLessThanOrEqual((panel?.x ?? 0) + 1);
    expect(stage?.width).toBeLessThan(before?.width ?? 0);
    // Focus stays where it was; the panel is no dialog.
    await expect(page.getByRole('dialog')).toHaveCount(0);

    // Vollbild covers the page column. The bar keeps the way back, Rückgängig, Σ and ⋮; what
    // writes on the page is gone with the page, its keys too.
    await page.keyboard.press('f');
    const full = await panelOf(page).boundingBox();
    expect(full?.x).toBe(0);
    expect(full?.width).toBe(1280);
    for (const id of ['nav.back', 'edit.undo', 'view.typeset', 'more.open']) {
      await expect(page.locator(`.bar [data-action="${id}"]`)).toBeVisible();
    }
    for (const id of ['pen.main', 'pen.marker', 'tool.eraser', 'tool.lasso', 'insert.sheet']) {
      await expect(page.locator(`[data-action="${id}"]`)).toHaveCount(0);
    }
    await expect(page.locator('.stage')).toHaveJSProperty('inert', true);
    // The focus is in the panel and stays there on the way back to Beides.
    await expect(panelOf(page)).toBeFocused();
    await page.keyboard.press('f');
    await expect(page.locator('[data-action="pen.main"]')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('.stage')).toHaveJSProperty('inert', false);
    // Esc and F leave Vollbild; Esc never closes the panel.
    await page.locator('[data-action="typeset.fullscreen"]').click();
    expect((await panelOf(page).boundingBox())?.x).toBe(0);
    await page.keyboard.press('Escape');
    expect((await panelOf(page).boundingBox())?.x).toBeGreaterThan(600);
    await page.keyboard.press('Escape');
    await expect(panelOf(page)).toBeVisible();
    await page.keyboard.press('f');
    await page.keyboard.press('f');
    expect((await panelOf(page).boundingBox())?.x).toBeGreaterThan(600);
    // Σ and V close it, no second button in the header does; the focus goes to Σ.
    await expect(panelOf(page).getByRole('button', { name: 'Schließen' })).toHaveCount(0);
    await typesetButton(page).click();
    await expect(panelOf(page)).toHaveCount(0);
    await typesetButton(page).click();
    await firstBlock(page).focus();
    await page.keyboard.press('v');
    await expect(panelOf(page)).toHaveCount(0);
    await expect(typesetButton(page)).toBeFocused();
    // The device remembers the state.
    const prefs = await core<{ typeset_view: string }>(page, 'prefs.get');
    expect(prefs.typeset_view).toBe('closed');
    expect(errors).toEqual([]);
  });
});

test('a tooltip of the bar hangs over the panel, not behind it', async ({ page }) => {
  await openLectureToCheck(page);
  await openPanel(page);
  await settledBox(page);
  await typesetButton(page).hover();
  const tooltip = page.locator('.bar .tooltip', { hasText: 'Reinschrift' });
  await expect(tooltip).toBeVisible();
  const onTop = await tooltip.evaluate((el: HTMLElement) => {
    // It lets the pointer through; for this look it does not.
    el.style.pointerEvents = 'auto';
    const r = el.getBoundingClientRect();
    return document.elementFromPoint(r.x + r.width / 2, r.bottom - 4)?.closest('.tooltip') === el;
  });
  expect(onTop).toBe(true);
});

test.describe('with a pen', () => {
  test.skip(({ browserName }) => browserName !== 'chromium', 'pen input through CDP');

  test('the page stays writable beside the panel (criterion 1)', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const cdp = await page.context().newCDPSession(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    const strokes = async () =>
      (await blocksOf(page, lecture)).reduce((n, b) => n + b.strokes.length, 0);
    const before = await strokes();
    await path(cdp, dash(stage.x + 60, stage.y + stage.height - 60));
    // The stroke is saved and joins the typeset document.
    await expect.poll(strokes).toBe(before + 1);
  });

  test('nothing in the panel changes while the pen is down, also when a reading arrives (criterion 7)', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    const cdp = await page.context().newCDPSession(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    const x = stage.x + 60;
    const y = stage.y + stage.height - 120;
    // The first stroke is read 1.5 s after its lift; the second contact is down at that time.
    await path(cdp, dash(x, y));
    const dots = panelOf(page).locator('li[data-status="reading"]');
    await expect(dots).toHaveCount(1);
    await probe(page);
    await hold(page, cdp, x, y + 60, 1600);
    // While the pen was down: no call to the core and no change of the DOM.
    expect((await calls(page)).filter((c) => c.down)).toEqual([]);
    expect(await mutations(page)).toEqual([]);
    // At the lift the readings show: of the first stroke at once, of the second when it is read.
    await expect.poll(async () => dots.count(), { timeout: 4000 }).toBe(0);
  });

  test('a lasso selection on the page highlights its blocks (criterion 3)', async ({ page }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    const cdp = await page.context().newCDPSession(page);
    await page.locator('[data-action="tool.lasso"]').click();
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    // A loop around the top of the first page: the heading and the automaton.
    const [x0, y0, x1, y1] = [
      stage.x + 20,
      stage.y + 20,
      stage.x + stage.width - 20,
      stage.y + 300,
    ];
    await path(cdp, [
      [x0, y0],
      [x1, y0],
      [x1, y1],
      [x0, y1],
      [x0, y0 + 2],
    ]);
    await expect(panelOf(page).locator('li.selected').first()).toBeVisible();
  });
});

test.describe('linking the panes (criterion 3)', () => {
  test('tapping a block marks its strokes on the page within 100 ms', async ({
    page,
    browserName,
  }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    const block = panelOf(page).locator('button[data-block]').nth(2);
    // Measured once the opening of the panel is painted, and the best of three: a CI runner that is
    // busy with something else for a moment is not the app. The 100 ms are the budget of the web
    // lane (docs/budgets.md, row 5), kept in Chromium: 40 to 80 ms on a CPU slowed six times.
    // WebKit on the runner paints in software beside a second worker and needs 100 to 130 ms;
    // there the limit only catches a tap that hangs.
    const took = await block.evaluate(async (el) => {
      const frame = () => new Promise<number>((resolve) => requestAnimationFrame(resolve));
      const settled = async () => {
        for (let calm = 0, last = await frame(), i = 0; calm < 5 && i < 200; i++) {
          const now = await frame();
          calm = now - last < 40 ? calm + 1 : 0;
          last = now;
        }
      };
      const tries: number[] = [];
      for (let i = 0; i < 3; i++) {
        await settled();
        const start = performance.now();
        (el as HTMLButtonElement).click();
        while (!document.querySelector('.mark') && performance.now() - start < 1000) await frame();
        tries.push(document.querySelector('.mark') ? performance.now() - start : Infinity);
        if (i < 2) (el as HTMLButtonElement).click();
        while (i < 2 && document.querySelector('.mark')) await frame();
      }
      return Math.min(...tries);
    });
    expect(took).toBeLessThan(browserName === 'webkit' ? 300 : 100);
    const mark = await page.locator('.mark').boundingBox();
    const stage = await page.locator('.stage').boundingBox();
    // On the page, in view.
    expect(mark?.x).toBeGreaterThanOrEqual(stage?.x ?? 0);
    expect((mark?.y ?? 0) + (mark?.height ?? 0)).toBeLessThanOrEqual(
      (stage?.y ?? 0) + (stage?.height ?? 0) + 8,
    );
    await block.click();
    await expect(page.locator('.mark')).toHaveCount(0);
  });
});

test.describe('correcting (criteria 4, 5, 6, 8)', () => {
  test('an alternative takes two taps; undo takes it back', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    await expect(checkEntry(page)).toHaveText(`${before} Lesarten prüfen`);
    // Tap 1: the block; tap 2: its first alternative.
    const open = await sharedInDocument(page);
    await open.locator('[data-action="block.alt"]').first().click();
    await expect.poll(() => toCheckOf(page, lecture)).toBe(before - 1);
    // The count goes down with it.
    await expect(checkEntry(page)).toHaveText(`${before - 1} Lesarten prüfen`);
    // Saved: no underline, confirmed, the person's own text.
    await expect(open.locator('.pg-unsure')).toHaveCount(0);
    const corrected = (await blocksOf(page, lecture)).filter((b) => b.origin?.corrected);
    expect(corrected).toHaveLength(1);
    expect(corrected[0]?.status).toBe('confirmed');
    // Said in the place of the question, and to a screen reader.
    await expect(open.locator('.settled')).toHaveText('Lesart korrigiert.');
    await expect(open.locator('[data-action="block.confirm"]')).toHaveCount(0);
    // Rückgängig takes the correction back.
    await page.keyboard.press('Control+z');
    await expect.poll(() => toCheckOf(page, lecture)).toBe(before);
    await expect(open.locator('[data-action="block.confirm"]')).toBeVisible();
  });

  test('identical readings are one entry, and one decision corrects them all', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    const open = await firstToCheck(page);
    // Seven readings, three of them the same: five entries.
    await expect(panelOf(page).locator('button[data-block]')).toHaveCount(before - 2);
    await expect(open.locator('.where')).toContainText('3×');
    await expect(open.locator('.where')).toContainText('3 gleiche Lesarten');
    await listenTo(page);
    await open.locator('[data-action="block.alt"]').first().click();
    await expect.poll(() => toCheckOf(page, lecture)).toBe(before - 3);
    await expect(entriesOf(page).first()).toContainText('3 Lesarten korrigiert.');
    await expect(panelOf(page).locator('header')).toContainText(`${before - 3} offen`);
    expect(await heard(page)).toEqual(['3 Lesarten korrigiert.']);
    // Nothing is left in the course to offer the same correction for.
    await expect(panelOf(page).locator('[data-action="block.sameFix"]')).toHaveCount(0);
  });

  test('an entry of the check list names its page and marks what is uncertain', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    await checkEntry(page).click();
    const entries = panelOf(page).locator('ul.blocks > li');
    for (const entry of await entries.all()) {
      await expect(entry.locator('.where')).toContainText(/^\s*Seiten? \d/);
      await expect(entry.locator('.pg-unsure').first()).toBeAttached();
    }
    // Also under a superscript: L(M) = { w ∈ Σ* | … }.
    const language = entries.filter({ hasText: 'Σ' }).filter({ hasText: 'L' }).first();
    await expect(language.locator('.pg-unsure').first()).toBeVisible();
  });

  test('LaTeX bearbeiten: Enter saves a source that parses, never one that does not', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const open = await sharedInDocument(page);
    await open.locator('[data-action="block.edit"]').click();
    const field = open.getByRole('textbox', { name: 'LaTeX dieses Blocks' });
    await expect(field).toBeFocused();
    // The reading becomes the field in the same box.
    await expect(open.locator('button[data-block]')).toBeHidden();
    const preview = open.getByRole('group', { name: 'Vorschau' });
    await field.fill('\\delta(q_0, \\varepsilon) = \\frac{1}{');
    // While typing the last formula that could be set stays, and the message waits for a pause.
    await expect(preview.locator('.katex')).toBeVisible();
    const message = open.getByText('In Zeile 1 fehlt eine schließende Klammer.');
    await expect(message).toHaveCount(0);
    await expect(message).toHaveCount(1);
    await expect(open.getByRole('alert')).toHaveCount(1);
    // Übernehmen can always be pressed: it leads to the message, with the caret in the field.
    await open.getByRole('button', { name: 'Übernehmen' }).click();
    await expect(field).toBeFocused();
    await expect(field).toHaveAttribute('aria-invalid', 'true');
    await expect(field).toHaveAccessibleDescription('In Zeile 1 fehlt eine schließende Klammer.');
    await expect(message).toBeVisible();
    await expect(field).toHaveValue('\\delta(q_0, \\varepsilon) = \\frac{1}{');
    expect((await blocksOf(page, lecture)).filter((b) => b.origin?.corrected)).toHaveLength(0);
    // Shift+Enter adds a line; the message goes once the source parses.
    await field.fill('\\delta(q_0, \\varepsilon)');
    await expect(open.getByText('In Zeile 1 fehlt eine schließende Klammer.')).toHaveCount(0);
    await field.press('Shift+Enter');
    await field.pressSequentially(' = q_0');
    await expect(field).toHaveValue('\\delta(q_0, \\varepsilon)\n = q_0');
    // The live preview shows the formula.
    await expect(preview.locator('.katex')).toBeVisible();
    await field.press('Enter');
    await expect(field).toHaveCount(0);
    const saved = (await blocksOf(page, lecture)).find((b) => b.origin?.corrected);
    expect(saved?.content.tex).toBe('\\delta(q_0, \\varepsilon)\n = q_0');
    // Esc leaves without saving.
    await open.locator('[data-action="block.edit"]').click();
    await open.getByRole('textbox').fill('x');
    await open.getByRole('textbox').press('Escape');
    await expect(open.getByRole('textbox')).toHaveCount(0);
    expect((await blocksOf(page, lecture)).find((b) => b.origin?.corrected)?.content.tex).toBe(
      '\\delta(q_0, \\varepsilon)\n = q_0',
    );
  });

  test('the same fix in the course is one tap and one undo step', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    // In the document each of the shared misreadings stands alone.
    const open = await sharedInDocument(page);
    const before = await toCheckOf(page, lecture);
    await open.locator('[data-action="block.alt"]').first().click();
    const offer = panelOf(page).locator('[data-action="block.sameFix"]');
    await expect(offer).toHaveText('Auch 2 gleiche im Kurs korrigieren');
    // It may come where the finger still is, so for 600 ms after the decision it takes no tap.
    await page.waitForTimeout(700);
    await offer.click();
    await expect.poll(() => toCheckOf(page, lecture)).toBe(before - 3);
    await expect(panelOf(page).locator('[aria-live="polite"]')).toHaveText(
      '2 gleiche Lesarten korrigiert.',
    );
    await page.keyboard.press('Control+z');
    await expect.poll(() => toCheckOf(page, lecture)).toBe(before - 1);
  });

  test('"Stimmt so" confirms an uncertain reading, so the export counts it no more', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    const unchecked = async () =>
      (await core<{ unchecked: number }>(page, 'export.info', lecture)).unchecked;
    const before = await unchecked();
    await openPanel(page);
    const open = await toCheckAt(page, 1);
    // Übernehmen belongs to the LaTeX field alone.
    await expect(open.getByRole('button', { name: 'Übernehmen' })).toHaveCount(0);
    await listenTo(page);
    await open.getByRole('button', { name: 'Stimmt so' }).click();
    await expect.poll(unchecked).toBe(before - 1);
    await expect(entriesOf(page).nth(1)).toContainText('Lesart bestätigt.');
    // The same words again, for the next entry, are news again for a screen reader.
    await listTakesTaps(page);
    await open.getByRole('button', { name: 'Stimmt so' }).click();
    await expect.poll(unchecked).toBe(before - 2);
    await expect.poll(() => heard(page)).toEqual(['Lesart bestätigt.', 'Lesart bestätigt.']);
  });

  test('a reading KaTeX rejects shows its ink with the solid line and the message', async ({
    page,
  }) => {
    await openLectureToCheck(page, 'mock=latex-invalid');
    await openPanel(page);
    const open = await firstToCheck(page);
    await expect(open).toHaveAttribute('data-status', 'parse_error');
    await expect(open.locator('canvas.crop.bad')).toBeVisible();
    await expect(open.getByText('Diese Lesart lässt sich nicht setzen.')).toBeVisible();
    await expect(open.locator('[data-action="block.confirm"]')).toHaveCount(0);
    await open.locator('[data-action="block.edit"]').click();
    const field = open.getByRole('textbox');
    await expect(field).toHaveValue('\\frac{n(n+1)}{2');
    // Corrected, the rejected reading is an alternative the panel cannot set: no empty chip.
    await field.fill('\\frac{n(n+1)}{2}');
    await field.press('Enter');
    await expect(entriesOf(page).first()).toContainText('Lesart korrigiert.');
    await listTakesTaps(page);
    await entriesOf(page).first().locator('button[data-block]').click();
    const corrected = panelOf(page).locator('li.expanded');
    await expect(corrected).toHaveAttribute('data-status', 'confirmed');
    await expect(corrected.locator('[data-action="block.edit"]')).toBeVisible();
    await expect(corrected.locator('[data-action="block.alt"]')).toHaveCount(0);
  });

  test('the filter ends in "Nichts mehr zu prüfen." and goes back to all blocks', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    await checkEntry(page).click();
    const header = panelOf(page).locator('header');
    await expect(header.getByRole('heading', { name: 'Lesarten prüfen' })).toBeVisible();
    await expect(header).toContainText('7 offen');
    await expect(header.getByRole('button', { name: 'Alle Blöcke' })).toBeVisible();
    // Each one corrected with its first alternative, one tap each: the next one opens by itself.
    // Corrected blocks stay in the list.
    const count = await entriesOf(page).count();
    await firstBlock(page).click();
    while ((await toCheckOf(page, lecture)) > 0) {
      const left = await toCheckOf(page, lecture);
      await panelOf(page).locator('li.expanded [data-action="block.alt"]').first().click();
      await expect.poll(() => toCheckOf(page, lecture)).toBeLessThan(left);
      await listTakesTaps(page);
    }
    await expect(entriesOf(page)).toHaveCount(count);
    await expect(panelOf(page).getByText('Nichts mehr zu prüfen.')).toBeVisible();
    await expect(header).not.toContainText('offen');
    await checkEntry(page).click();
    await expect(checkEntry(page)).toHaveCount(0);
    await expect(panelOf(page).getByText('Nichts mehr zu prüfen.')).toHaveCount(0);
  });
});

test.describe('findings of the review of #63', () => {
  test('a reading with a dollar sign or a backslash in its text shows that text', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const block = (await blocksOf(page, lecture)).find((b) => b.content.kind === 'text');
    if (!block) throw new Error('no text block');
    // Written by another device: the UI's own field never saves an open dollar.
    const { session } = await core<{ session: string }>(page, 'session.open', {});
    await core(page, 'reading.correct', {
      session,
      page: (block as unknown as { page: string }).page,
      anchor: block.strokes[0],
      text: 'kostet 5$ pro Monat, \\o/',
    });
    await expect(panelOf(page).getByText('kostet 5$ pro Monat, \\o/')).toBeVisible();
  });

  test('an alternative that could not be saved says so under the block', async ({ page }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    const open = await firstToCheck(page);
    await probe(page, { refuse: ['reading.correct'] });
    await open.locator('[data-action="block.alt"]').first().click();
    await expect(
      open.getByText('Die Korrektur ließ sich nicht speichern. Versuche es erneut.'),
    ).toBeVisible();
  });

  test('the ink crops paint when the panel is open from the start', async ({ page }) => {
    const lecture = await openLectureToCheck(page, 'mock=no-reader');
    // The device keeps the panel open; the lecture opens again with it, before its ink is there.
    await page.keyboard.press('v');
    await expect
      .poll(async () => (await core<{ typeset_view: string }>(page, 'prefs.get')).typeset_view)
      .toBe('open');
    await page.evaluate((c) => (location.hash = `#/course/${c}`), lecture.course);
    await expect(panelOf(page)).toHaveCount(0);
    await page.evaluate(
      (l) => (location.hash = `#/course/${l.course}/lecture/${l.section}`),
      lecture,
    );
    const crops = panelOf(page).locator('canvas.crop');
    await expect(crops.first()).toBeVisible();
    await expect(crops.first()).toHaveAttribute('data-painted', '');
  });

  test('the panel opens at the page in view, also when the lecture opens with it', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    const blocks = await blocksOf(page, lecture);
    const last = blocks.at(-1);
    if (!last) throw new Error('no blocks');
    const lastBlock = panelOf(page).locator('button[data-block]').last();
    const openAt = `#/course/${lecture.course}/lecture/${lecture.section}/page/${last.page}`;
    await page.evaluate((hash) => (location.hash = hash), `#/course/${lecture.course}`);
    await expect(page.locator('.stage')).toHaveCount(0);
    await page.evaluate((hash) => (location.hash = hash), openAt);
    await editorReady(page);
    await openPanel(page);
    await expect(lastBlock).toBeInViewport();

    // Again with the panel open from the start.
    await page.evaluate((hash) => (location.hash = hash), `#/course/${lecture.course}`);
    await expect(panelOf(page)).toHaveCount(0);
    await page.evaluate((hash) => (location.hash = hash), openAt);
    await expect(lastBlock).toBeInViewport();
  });

  test('the panel the device keeps open is open when the preferences come after the editor', async ({
    page,
  }) => {
    // As at the start of the app: it opens the last page at once, and the preferences follow.
    await page.addInitScript((name) => {
      let mock: Mock | undefined;
      Object.defineProperty(globalThis, name, {
        configurable: true,
        get: () => mock,
        set: (made: Mock) => {
          mock = made;
          const call = made.call.bind(made);
          const later = new Promise<void>((resolve) =>
            Object.assign(globalThis, { sendPrefs: resolve }),
          );
          made.call = async (op, args) => {
            if (op !== 'prefs.get') return call(op, args);
            await later;
            return { ...((await call(op, args)) as object), typeset_view: 'open' };
          };
        },
      });
    }, mockOf);
    await openLectureToCheck(page);
    await expect(panelOf(page)).toHaveCount(0);
    await page.evaluate(() => (globalThis as unknown as { sendPrefs(): void }).sendPrefs());
    await expect(panelOf(page).locator('button[data-block]').first()).toBeVisible();
    await expect(typesetButton(page)).toHaveAttribute('aria-pressed', 'true');
  });
});

test.describe('the read loop (docs/api/test3.md §2, §4, §7)', () => {
  test('a burst of readings is one reload of the document', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    const todo = (await blocksOf(page, lecture)).filter((b) => b.status === 'uncertain');
    await expect(checkEntry(page)).toHaveText(`${before} Lesarten prüfen`);
    await probe(page);
    // Four readings change at once, as when the reader finishes a page. Each tells the course.
    await page.evaluate(
      async ({ mock, blocks }) => {
        const api = (globalThis as unknown as Record<string, Mock | undefined>)[mock];
        if (!api) throw new Error('no mock');
        const { session } = (await api.call('session.open', {})) as { session: string };
        for (const { page, anchor } of blocks) {
          await api.call('reading.correct', { session, page, anchor, text: 'x' });
        }
      },
      {
        mock: mockOf,
        blocks: todo.slice(0, 4).map((b) => ({ page: b.page, anchor: b.strokes[0] ?? '' })),
      },
    );
    await expect(checkEntry(page)).toHaveText(`${before - 4} Lesarten prüfen`);
    // Longer than the writing pause (0.8 s) after which a change of the course is read: each
    // correction told of both, and one answer is enough for them all.
    await page.waitForTimeout(1300);
    const reloads = (await calls(page)).filter((c) => c.op === 'typeset.get');
    expect(reloads).toHaveLength(1);
  });

  test('a line that continues is set in the paragraph of the line before it', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const all = await blocksOf(page, lecture);
    const at = all.findIndex((b) => b.continues);
    const [above, line] = [all[at - 1], all[at]];
    if (!above || !line) throw new Error('the demo has a paragraph of two lines');
    const paragraph = panelOf(page).locator('li', {
      hasText: 'Die Potenzmengenkonstruktion macht aus jedem NEA einen DEA',
    });
    await expect(paragraph).toHaveCount(1);
    await expect(paragraph.locator('button[data-block]')).toHaveCount(1);

    // The tap opens the line under the pen: only it is marked, and its strokes on the page.
    const second = paragraph.locator('[data-line]').nth(1);
    await second.click({ position: { x: 4, y: 4 } });
    await expect(paragraph).toHaveClass(/expanded/);
    await expect(second).toHaveClass(/active/);
    await expect(paragraph.locator('[data-line]').first()).not.toHaveClass(/active/);
    await expect(page.locator('.mark')).toBeVisible();

    // LaTeX bearbeiten edits this line; the paragraph stays in view above the field.
    await paragraph.locator('[data-action="block.edit"]').click();
    const field = paragraph.getByRole('textbox');
    await expect(field).toHaveValue('einen DEA, dessen Zustände Teilmengen von $Q$ sind.');
    await expect(paragraph.locator('button[data-block]')).toBeVisible();
    await field.fill('einen DEA mit $2^Q$ als Zustandsmenge.');
    await field.press('Enter');
    await expect(paragraph).toContainText('einen DEA mit');
    const saved = (await blocksOf(page, lecture)).filter((b) => b.origin?.corrected);
    expect(saved.map((b) => b.strokes)).toEqual([line.strokes]);
    // The line stays in its paragraph, and the focus on it.
    await expect(paragraph.locator('[data-line]')).toHaveCount(2);
    await expect(paragraph.locator('button[data-block]')).toBeFocused();

    // K and J go line by line, also inside a paragraph.
    await page.keyboard.press('k');
    await expect(paragraph.locator('[data-line]').first()).toHaveClass(/active/);
    await page.keyboard.press('j');
    await expect(second).toHaveClass(/active/);
    // Esc closes it, on the paragraph.
    await page.keyboard.press('Escape');
    await expect(paragraph).not.toHaveClass(/expanded/);
    await expect(paragraph.locator('button[data-block]')).toBeFocused();
  });

  test('a line to check stands alone until it is confirmed, then joins with the focus', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    // The second line of the paragraph is uncertain until somebody confirms it.
    await page.evaluate((name) => {
      const api = (globalThis as unknown as Record<string, Mock | undefined>)[name];
      if (!api) throw new Error('no mock');
      const call = api.call.bind(api);
      let confirmed = false;
      api.call = async (op, args) => {
        if (op === 'reading.accept') confirmed = true;
        const answer = await call(op, args);
        if (op !== 'typeset.get' || confirmed) return answer;
        const doc = answer as { blocks: { continues?: boolean; status: string }[] };
        for (const b of doc.blocks) if (b.continues) b.status = 'uncertain';
        return doc;
      };
    }, mockOf);
    await openPanel(page);
    const alone = panelOf(page).locator('li[data-status="uncertain"]', {
      hasText: 'einen DEA, dessen Zustände',
    });
    await expect(alone).toHaveCount(1);
    await expect(alone).not.toContainText('Die Potenzmengenkonstruktion');
    await alone.locator('button[data-block]').focus();
    await page.keyboard.press('Enter');
    await alone.getByRole('button', { name: 'Stimmt so' }).focus();
    await page.keyboard.press('Enter');
    const paragraph = panelOf(page).locator('li', {
      hasText: 'Die Potenzmengenkonstruktion macht aus jedem NEA einen DEA',
    });
    await expect(paragraph).toHaveCount(1);
    await expect(paragraph.locator('[data-line]').nth(1)).toHaveClass(/active/);
    await expect(paragraph.locator('button[data-block]')).toBeFocused();
  });

  test('a slide is a figure with its picture, also far from the page in view', async ({ page }) => {
    await openLectureToCheck(page);
    await page.evaluate((name) => {
      const api = (globalThis as unknown as Record<string, Mock | undefined>)[name];
      api?.dropPdf('Folien.pdf', api.demoPdf(12));
    }, mockOf);
    await expect(page.locator('.toast')).toContainText(/12 Seiten zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    await openPanel(page);
    const figure = panelOf(page).getByRole('img', { name: 'Folie 12' });
    await figure.scrollIntoViewIfNeeded();
    const canvas = figure.locator('canvas');
    await expect(canvas).toHaveAttribute('data-painted', '');
    // The slide itself, not the bare paper the engine paints for a page it is not near.
    const dark = await canvas.evaluate((el: HTMLCanvasElement) => {
      const data = el.getContext('2d')?.getImageData(0, 0, el.width, el.height).data ?? [];
      let n = 0;
      for (let i = 0; i < data.length; i += 4) if ((data[i] ?? 255) < 120) n++;
      return n;
    });
    expect(dark).toBeGreaterThan(50);
    // It covers the ruling of the page, as in the editor: the empty strip at its foot is even.
    const shades = await canvas.evaluate((el: HTMLCanvasElement) => {
      const { width: w, height: h } = el;
      const foot = el.getContext('2d')?.getImageData(w * 0.1, h * 0.9, w * 0.3, h * 0.05).data;
      const seen = new Set<string>();
      for (let i = 0; i < (foot?.length ?? 0); i += 4) seen.add(String(foot?.slice(i, i + 3)));
      return seen.size;
    });
    expect(shades).toBe(1);
    // Nothing to correct on a slide.
    await figure.click();
    await expect(panelOf(page).locator('li.expanded [data-action]')).toHaveCount(0);
  });
});

test.describe('keyboard (criteria 9, 13)', () => {
  test('V, Tab, Enter, E, Enter, Esc; 1 picks an alternative only in the panel', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    await page.keyboard.press('v');
    await expect(panelOf(page)).toBeVisible();
    await checkEntry(page).focus();
    await page.keyboard.press('Enter');
    // The entry is gone from the header: the focus is on the first reading to check.
    await expect(firstBlock(page)).toBeFocused();
    await page.keyboard.press('Enter');
    const open = panelOf(page).locator('li.expanded');
    await expect(open).toHaveCount(1);
    await page.keyboard.press('e');
    const field = open.getByRole('textbox');
    await expect(field).toBeFocused();
    // In the field every key is text: 1, E, J and V switch nothing and close nothing.
    await field.fill('');
    await field.pressSequentially('1EJV');
    await expect(field).toHaveValue('1EJV');
    await expect(panelOf(page)).toBeVisible();
    await expect(page.locator('[data-action="pen.main"]')).toHaveAttribute('aria-pressed', 'true');
    await field.press('Escape');
    await expect(field).toHaveCount(0);
    await expect(firstBlock(page)).toBeFocused();
    // 1 in the panel picks the first alternative.
    const before = await toCheckOf(page, lecture);
    await page.keyboard.press('1');
    await expect.poll(() => toCheckOf(page, lecture)).toBe(before - 3);
    // 2 on the page is the Textmarker, 1 the Stift: the page's keys stay the page's.
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    await page.keyboard.press('2');
    await expect(page.locator('[data-action="pen.marker"]')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await page.keyboard.press('1');
    await expect(page.locator('[data-action="pen.main"]')).toHaveAttribute('aria-pressed', 'true');
    // J and K move between blocks inside the panel.
    await firstBlock(page).focus();
    await page.keyboard.press('j');
    await expect(panelOf(page).locator('button[data-block]').nth(1)).toBeFocused();
    await page.keyboard.press('k');
    await expect(firstBlock(page)).toBeFocused();
  });
});

test.describe('screen readers (criterion 10)', () => {
  test('a region named Reinschrift, uncertain tokens said as unsicher', async ({ page }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    await expect(panelOf(page)).toHaveCount(1);
    await expect(panelOf(page).locator('.pg-unsure').first()).toBeVisible();
    await expect(
      panelOf(page).locator('.visually-hidden', { hasText: 'unsicher' }).first(),
    ).toBeAttached();
  });
});

test.describe('medium and compact (criterion 11)', () => {
  for (const [width, height] of [
    [800, 1280],
    [700, 1000],
  ] as const) {
    test(`${width} × ${height}: below the page over the whole width, which stays whole`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height });
      await openLectureToCheck(page);
      const before = await page.locator('.stage').boundingBox();
      await openPanel(page);
      const panel = await settledBox(page);
      expect(panel).toMatchObject({ x: 0, width });
      expect(Math.abs((panel?.height ?? 0) - height * 0.4)).toBeLessThan(2);
      expect((panel?.y ?? 0) + (panel?.height ?? 0)).toBe(height);
      // The page keeps its width and ends where the panel begins.
      const stage = await page.locator('.stage').boundingBox();
      expect(stage).toMatchObject({ x: 0, width, y: before?.y });
      expect((stage?.y ?? 0) + (stage?.height ?? 0)).toBeLessThanOrEqual((panel?.y ?? 0) + 1);
      await expect(panelOf(page).locator('[data-action="typeset.fullscreen"]')).toBeVisible();
      // The page indicator belongs to the page.
      await page.mouse.move(width / 2, 300);
      await page.mouse.wheel(0, 400);
      const indicator = await page.locator('.indicator').boundingBox();
      expect((indicator?.y ?? 0) + (indicator?.height ?? 0)).toBeLessThan(panel?.y ?? 0);
    });
  }

  test('700 × 900: the offer of the same fix comes into view after a correction', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 700, height: 900 });
    await openLectureToCheck(page);
    await openPanel(page);
    const face = panelOf(page).locator('button[data-block]').nth(3);
    await face.click();
    // The open block fills the low panel; its end, where the offer stands, is below the edge.
    await face.evaluate((el) => el.scrollIntoView({ block: 'start' }));
    await page.keyboard.press('1');
    const offer = panelOf(page).locator('[data-action="block.sameFix"]');
    await expect(offer).toHaveText('Auch 2 gleiche im Kurs korrigieren');
    await expect(offer).toBeInViewport({ ratio: 1 });
  });

  test('800 × 1280: the pen writes above the panel', async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium', 'pen input through CDP');
    await page.setViewportSize({ width: 800, height: 1280 });
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const cdp = await page.context().newCDPSession(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    const strokes = async () =>
      (await blocksOf(page, lecture)).reduce((n, b) => n + b.strokes.length, 0);
    const before = await strokes();
    await path(cdp, dash(stage.x + stage.width - 160, stage.y + stage.height - 60));
    await expect.poll(strokes).toBe(before + 1);
  });

  test('412 × 915: a full-screen sheet: the focus goes in, the page behind is inert, Esc closes', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 412, height: 915 });
    await openLectureToCheck(page);
    await expect(typesetButton(page)).toHaveCount(0);
    const more = page.locator('[data-action="more.open"]');
    for (const close of ['Schließen', 'Escape']) {
      await more.click();
      await page.getByRole('menuitem', { name: 'Reinschrift' }).click();
      await expect(panelOf(page)).toBeFocused();
      expect(await settledBox(page)).toEqual({ x: 0, y: 0, width: 412, height: 915 });
      await expect(page.locator('.stage')).toHaveJSProperty('inert', true);
      await expect(page.locator('.editor > .bar')).toHaveJSProperty('inert', true);
      const header = panelOf(page).locator('header');
      await expect(header.locator('[data-action="typeset.fullscreen"]')).toHaveCount(0);
      if (close === 'Escape') {
        // Esc closes the open block first, then the sheet.
        await firstBlock(page).click();
        await page.keyboard.press('Escape');
        await expect(panelOf(page).locator('li.expanded')).toHaveCount(0);
        await page.keyboard.press('Escape');
      } else await header.getByRole('button', { name: close }).click();
      await expect(panelOf(page)).toHaveCount(0);
      await expect(page.locator('.editor > .bar')).toHaveJSProperty('inert', false);
      await expect(more).toBeFocused();
    }
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow).toBe(0);
  });
});

test.describe('an open block where the page is not beside it', () => {
  for (const [what, size, key] of [
    ['the sheet', { width: 412, height: 915 }, undefined],
    ['Vollbild', { width: 1280, height: 800 }, 'f'],
  ] as const) {
    test(`${what} shows its handwriting over the reading`, async ({ page }) => {
      await page.setViewportSize(size);
      await openLectureToCheck(page);
      await openPanel(page);
      const open = await toCheckAt(page, 1);
      if (key) {
        // Beside the page the page itself shows it.
        await expect(open.locator('.source')).toHaveCount(0);
        await page.keyboard.press(key);
      }
      await expect(open.locator('.source canvas.crop')).toHaveAttribute('data-painted', '');
      const crop = await open.locator('.source').boundingBox();
      const reading = await open.locator('.typeset').boundingBox();
      expect((crop?.y ?? 0) + (crop?.height ?? 0)).toBeLessThanOrEqual((reading?.y ?? 0) + 1);
    });
  }
});

test.describe('the reader and the states (criterion 12)', () => {
  test('without a reader: unread blocks as ink and Einstellungen öffnen', async ({ page }) => {
    await openLectureToCheck(page, 'mock=no-reader');
    await openPanel(page);
    await expect(
      panelOf(page).getByText('Kein Gerät liest deine Handschrift gerade. Die Blöcke warten.'),
    ).toBeVisible();
    await expect(panelOf(page).locator('li[data-status="unread"] canvas').first()).toBeVisible();
    await expect(checkEntry(page)).toHaveCount(0);
    await panelOf(page).getByRole('button', { name: 'Einstellungen öffnen' }).click();
    await expect(page).toHaveURL(/#\/settings/);
  });

  test('with "Aus" the panel names the setting, not a missing device', async ({ page }) => {
    await openLectureToCheck(page, 'mock=no-reader');
    await openPanel(page);
    await panelOf(page).getByRole('button', { name: 'Einstellungen öffnen' }).click();
    await page.getByRole('radio', { name: 'Aus', exact: true }).click();
    await page.goBack();
    await expect(
      panelOf(page).getByText('Handschrift lesen ist aus. Die Blöcke warten.'),
    ).toBeVisible();
  });

  test('a missing model: one button loads it, and the blocks are read', async ({ page }) => {
    await openLectureToCheck(page, 'mock=no-model');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    await expect(row).toContainText('Zum Lesen braucht dieses Gerät ein Modell.');
    await expect(row.locator('code')).toHaveCount(0);
    await row.getByRole('button', { name: 'Modell laden (1,6 GB)' }).click();
    await expect(row).toContainText('Das Modell wird geladen');
    await expect(row).toHaveCount(0, { timeout: 5000 });
    await expect(panelOf(page).locator('li[data-status="unread"]')).toHaveCount(0);
  });

  test('a device that cannot load it: the command, with a button that copies it', async ({
    page,
    context,
    browserName,
  }) => {
    await openLectureToCheck(page, 'mock=no-download');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    await expect(row.locator('code')).toHaveCount(0);
    await row.getByRole('button', { name: /^Modell laden/ }).click();
    // Exactly what the core names: nothing in it is left to fill in.
    await expect(row.locator('code')).toHaveText('paigares models fetch');
    await expect(row).toContainText('--data');
    const copy = row.getByRole('button', { name: 'Befehl kopieren' });
    await expect(copy).toBeFocused();
    if (browserName !== 'chromium') return;
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await copy.click();
    await expect(row.getByRole('button', { name: 'Befehl kopiert' })).toBeVisible();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('paigares models fetch');
  });

  test('a download that breaks off says why, and goes on where it stopped', async ({ page }) => {
    await openLectureToCheck(page, 'mock=model-fail');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    await row.getByRole('button', { name: /^Modell laden/ }).click();
    await expect(row).toContainText('Das Modell wird geladen');
    // The button is gone; the keyboard stays in the panel, and only the start is announced.
    await expect(panelOf(page)).toBeFocused();
    await expect(row).toHaveAttribute('aria-live', 'off');
    await expect(row).toContainText('Prüfe deine Internetverbindung');
    await expect(row).not.toHaveAttribute('aria-live');
    await row.getByRole('button', { name: 'Erneut versuchen' }).click();
    await expect(row).toContainText('Das Modell wird geladen: 776 MB von 1,6 GB.');
    await expect(row).toHaveCount(0, { timeout: 5000 });
    await expect(panelOf(page).locator('li[data-status="unread"]')).toHaveCount(0);
  });

  test('no room for the model: how much it needs', async ({ page }) => {
    await openLectureToCheck(page, 'mock=no-model');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    await expect(row).toBeVisible();
    await answer(page, 'reader.status', {
      state: 'no_model',
      model: 'qwen3-vl-2b-q4',
      size: 1_552_463_168,
      error: {
        code: 'storage_full',
        msg_key: 'error.model_space',
        params: { needed: 1_820_000_000, free: 640_000_000 },
        retryable: true,
      },
    });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(row).toContainText(
      'Das Modell braucht 1,8 GB freien Speicher, auf diesem Gerät sind es 640 MB.',
    );
    await expect(row.getByRole('button', { name: 'Erneut versuchen' })).toBeVisible();
  });

  test('a download that cannot start says so and can be tried again', async ({ page }) => {
    await openLectureToCheck(page, 'mock=no-model');
    await openPanel(page);
    await probe(page, { refuse: ['reader.download'] });
    const row = panelOf(page).locator('[role="status"]');
    await row.getByRole('button', { name: /^Modell laden/ }).click();
    await expect(
      row.getByText('Das Modell ließ sich nicht laden. Versuche es erneut.'),
    ).toBeVisible();
    await expect(row.getByRole('button', { name: /^Modell laden/ })).toBeEnabled();
  });

  test('back in the window, the panel asks again whether the model is there', async ({ page }) => {
    await openLectureToCheck(page, 'mock=no-model');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    await expect(row).toBeVisible();
    // The command ran in a terminal: the core finds the model when it is asked (§3).
    await answer(page, 'reader.status', { state: 'ready', model: 'qwen3-vl-2b-q4', server: false });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(row).toHaveCount(0);
  });

  // Issue 122: with the model there and its program missing or broken, the row said the same as
  // with "Aus".
  test('the program that reads is missing: the way to what helps, and it is found', async ({
    page,
  }) => {
    await openLectureToCheck(page, 'mock=no-runtime');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    // What to install stands in Einstellungen, where there is room for it (settings.spec.ts).
    await expect(row.locator('p')).toHaveText('Zum Lesen deiner Handschrift fehlt ein Programm.');
    await expect(panelOf(page).locator('li[data-status="unread"] canvas').first()).toBeVisible();
    await row.getByRole('button', { name: 'Einstellungen öffnen' }).click();
    await expect(page.locator('#reading')).toBeFocused();
    await expect(page.locator('.reader')).toContainText('fehlt das Programm llama-server.');
    await page.goBack();
    await expect(row).toBeVisible();
    // Installed in a terminal: back in the window, the panel asks and the row goes.
    await answer(page, 'reader.status', { state: 'ready', model: 'qwen3-vl-2b-q4', server: false });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(row).toHaveCount(0);
  });

  test('the program that reads keeps failing: how, and Erneut versuchen', async ({ page }) => {
    await openLectureToCheck(page, 'mock=reader-failing');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    await expect(row.locator('p')).toHaveText(
      'Deine Handschrift wird nicht gelesen, weil das Programm dafür nicht funktioniert. Den ' +
        'Grund nennen die Einstellungen.',
    );
    await expect(panelOf(page).locator('li[data-status="unread"] canvas').first()).toBeVisible();
    await row.getByRole('button', { name: 'Erneut versuchen' }).click();
    await expect(row).toHaveCount(0);
    // The button is gone; the keyboard stays in the panel.
    await expect(panelOf(page)).toBeFocused();
    await expect(panelOf(page).locator('li[data-status="unread"]')).toHaveCount(0);
  });

  // Beauty round of 24 December 2026: the strong border had 2.7:1 on the warning fill, the button
  // stood under the sign on phones, and the sign beside the middle of the first line.
  for (const [width, height, beside] of [
    [412, 915, false],
    [1280, 800, false],
    [1920, 1080, true],
  ] as const) {
    test(`the warning's sign, text and button share their edges at ${width} px`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height });
      await openLectureToCheck(page, 'mock=reader-failing');
      await openPanel(page);
      const row = panelOf(page).locator('[role="status"]');
      const button = row.getByRole('button', { name: 'Erneut versuchen' });
      await expect(button).toBeVisible();
      // In one moment: the panel may still slide in.
      const { sign, text, press } = await row.evaluate((el) => {
        const box = (selector: string) => {
          const found = el.querySelector(selector);
          if (!found) throw new Error(`no ${selector}`);
          const { x, y, width } = found.getBoundingClientRect();
          return { x, y, width };
        };
        return { sign: box('p > svg'), text: box('p > span'), press: box('button') };
      });
      expect(Math.abs(sign.y - text.y)).toBeLessThanOrEqual(1);
      if (beside) expect(press.x).toBeGreaterThan(text.x + text.width);
      else expect(Math.abs(press.x - text.x)).toBeLessThanOrEqual(1);
      const edges = await edgeInThemes(page, button, row);
      expect(Object.keys(edges)).toHaveLength(19);
      for (const [theme, ratio] of Object.entries(edges)) {
        expect(ratio, theme).toBeGreaterThanOrEqual(3);
      }
    });
  }

  // The same round: nobody installs a program on a PATH there, and the core
  // cannot load the model (`find_curl` in crates/recognize), so there is nothing to press.
  test.describe('on Android', () => {
    test.use({ userAgent: ANDROID });

    for (const scenario of ['no-model', 'no-runtime', 'reader-failing']) {
      test(`the ink is not read here, and nothing is asked for (${scenario})`, async ({ page }) => {
        await openLectureToCheck(page, `mock=${scenario}`);
        await openPanel(page);
        const row = panelOf(page).locator('[role="status"]');
        await expect(row).toHaveText(
          'Deine Handschrift wird auf diesem Gerät nicht gelesen. Die Tinte bleibt, wie sie ist.',
        );
        await expect(row.getByRole('button')).toHaveCount(0);
      });
    }
  });

  // The same round: on phones and beside the page at 1280 px, strips of ink ran out of the panel.
  for (const [width, height] of [
    [412, 915],
    [1280, 800],
  ] as const) {
    test(`no strip of ink is wider than its column at ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await openLectureToCheck(page, 'mock=no-runtime');
      await openPanel(page);
      await expect(panelOf(page).locator('li canvas.crop').first()).toBeVisible();
      const seen = await panelOf(page)
        .locator('.scroll')
        .evaluate((scroll) => {
          const { left } = scroll.getBoundingClientRect();
          return {
            runsOut: scroll.scrollWidth - scroll.clientWidth,
            strips: [...scroll.querySelectorAll('canvas.crop')].map((el) => {
              const box = el.getBoundingClientRect();
              return {
                before: box.left - left,
                after: left + scroll.clientWidth - box.right,
              };
            }),
          };
        });
      expect(seen.runsOut).toBe(0);
      expect(seen.strips.length).toBeGreaterThan(3);
      for (const strip of seen.strips) {
        // The room at the end is at least the room at the start.
        expect(strip.after).toBeGreaterThanOrEqual(strip.before - 1);
      }
    });
  }

  test('the home server offline: a row without a button', async ({ page }) => {
    await openLectureToCheck(page, 'mock=reader-offline');
    await openPanel(page);
    const row = panelOf(page).locator('[role="status"]');
    await expect(row).toHaveText(
      'Der Heimserver ist nicht erreichbar. Die Blöcke werden gelesen, sobald er antwortet.',
    );
    await expect(row.getByRole('button')).toHaveCount(0);
  });

  test('an error says the handwriting is safe and tries again', async ({ page }) => {
    await openLectureToCheck(page, 'mock=typeset-fail');
    await page.keyboard.press('v');
    await expect(
      panelOf(page).getByText(
        'Die Reinschrift lässt sich gerade nicht zeigen. Deine Handschrift ist sicher.',
      ),
    ).toBeVisible();
    await expect(panelOf(page).getByRole('button', { name: 'Erneut versuchen' })).toBeVisible();
  });

  test('an empty lecture says what to do', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Kurs anlegen' }).click();
    await page.getByLabel('Name des Kurses').fill('Analysis');
    await page.getByLabel('Name des Kurses').press('Enter');
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await page.keyboard.press('v');
    await expect(
      panelOf(page).getByText(
        'Noch nichts zu lesen. Schreib auf die Seite, die Reinschrift folgt.',
      ),
    ).toBeVisible();
  });
});

test.describe('accessibility', () => {
  for (const scheme of ['light', 'dark'] as const) {
    test(`axe finds nothing serious or critical in the panel (${scheme})`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await openLectureToCheck(page);
      await openPanel(page);
      await firstToCheck(page);
      const { violations } = await new AxeBuilder({ page })
        .include('section[data-key-scope="panel"]')
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
      const serious = violations.filter((v) => v.impact === 'serious' || v.impact === 'critical');
      expect(serious.map((v) => `${v.id}: ${v.help}`)).toEqual([]);
    });
  }
});
