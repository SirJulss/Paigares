// The Reinschrift panel: findings of the code review of 23 December 2026 (docs/screens/latex-panel.md,
// "Correcting a reading"). Each test fails without its fix.

import { expect, test, type Page } from '@playwright/test';
import { calls, core, hold, mockOf, mutations, probe } from './editor-probe';
import { blocksOf, openLectureToCheck, openPanel, panelOf, toCheckOf } from './typeset-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

interface Mock {
  call(op: string, args: object): Promise<unknown>;
}

const block = (page: Page, n: number) => panelOf(page).locator('button[data-block]').nth(n);
const open = (page: Page) => panelOf(page).locator('li.expanded');
const field = (page: Page) => open(page).getByRole('textbox', { name: 'LaTeX dieses Blocks' });
const editing = (page: Page) => open(page).locator('[data-action="block.edit"]');

/** Opens the check list and its first entry: the lowest confidence, the shared misreading. */
async function firstToCheck(page: Page) {
  await panelOf(page).locator('[data-action="typeset.check"]').click();
  await block(page, 0).click();
  return open(page);
}

/** The LaTeX of the readings the person corrected or confirmed. */
async function corrected(page: Page, lecture: { course: string; section: string }) {
  return (await blocksOf(page, lecture))
    .filter((b) => b.origin?.corrected)
    .map((b) => b.content.tex);
}

/** From now on the core refuses `op` after `ms`, as a full disk does. */
function refuseLate(page: Page, op: string, ms: number, key = 'error.storage_full') {
  return page.evaluate(
    async ([mock, op, ms, key]) => {
      const api = (globalThis as unknown as Record<string, Mock | undefined>)[mock as string];
      if (!api) throw new Error('no mock');
      const call = api.call.bind(api);
      const BackendError: new (error: object) => Error = await call('no.such.operation', {}).then(
        () => Error as never,
        (e: Error) => e.constructor as never,
      );
      api.call = async (name, args) => {
        if (name !== op) return call(name, args);
        await new Promise((resolve) => setTimeout(resolve, ms as number));
        throw new BackendError({ code: 'internal', msg_key: key, retryable: false });
      };
    },
    [mockOf, op, ms, key] as const,
  );
}

test.describe('an alternative (finding 1)', () => {
  test('a double tap keeps the alternative that was tapped', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    // In the document; in the check list the next entry opens (the second rating, below).
    const shared = panelOf(page).locator('li[data-status="uncertain"]', { hasText: '3)' }).first();
    await shared.locator('button[data-block]').click();
    const box = await open(page).locator('[data-action="block.alt"]').first().boundingBox();
    if (!box) throw new Error('no alternative');
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    await page.mouse.click(x, y);
    await expect.poll(() => toCheckOf(page, lecture)).toBeLessThan(before);
    await page.waitForTimeout(150);
    // The replaced reading can stand under the finger now: it takes no tap yet.
    await page.mouse.click(x, y);
    await page.waitForTimeout(900);
    const saved = await corrected(page, lecture);
    expect(saved.length).toBeGreaterThan(0);
    expect([...new Set(saved)]).toEqual(['\\delta(q_0, \\varepsilon) = q_0']);
  });

  test('a held key 1 picks once', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    await firstToCheck(page);
    await page.keyboard.down('1');
    await expect.poll(() => toCheckOf(page, lecture)).toBeLessThan(before);
    for (let i = 0; i < 12; i++) {
      await page.keyboard.down('1');
      await page.waitForTimeout(80);
    }
    await page.keyboard.up('1');
    await page.waitForTimeout(200);
    expect([...new Set(await corrected(page, lecture))]).toEqual([
      '\\delta(q_0, \\varepsilon) = q_0',
    ]);
  });
});

test.describe('typed LaTeX is never lost (findings 2, 3, 9)', () => {
  test('a late answer for one block leaves the field open on another', async ({ page }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    await firstToCheck(page);
    await probe(page, { late: { 'reading.correct': 700 } });
    await open(page).locator('[data-action="block.alt"]').first().click();
    await block(page, 2).click();
    await editing(page).click();
    await field(page).fill('a^2 + b^2');
    // The answer for the first block arrives, and the document with it.
    await expect
      .poll(async () => (await calls(page)).filter((c) => c.op === 'typeset.get').length)
      .toBeGreaterThan(0);
    await page.waitForTimeout(300);
    await expect(field(page)).toHaveValue('a^2 + b^2');
    await expect(field(page)).toBeFocused();
  });

  test('the field keeps its text when its line joins the paragraph above it', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    // The first line of the paragraph is uncertain, so its second line stands alone.
    await page.evaluate((name) => {
      const w = globalThis as unknown as Record<string, unknown>;
      const api = w[name] as Mock;
      const call = api.call.bind(api);
      api.call = async (op, args) => {
        const answer = await call(op, args);
        if (op !== 'typeset.get' || w['lineAboveRead']) return answer;
        const doc = answer as { blocks: { continues?: boolean; status: string }[] };
        doc.blocks.forEach((b, i) => {
          const above = doc.blocks[i - 1];
          if (b.continues && above) above.status = 'uncertain';
        });
        return doc;
      };
    }, mockOf);
    await openPanel(page);
    const line = panelOf(page).locator('li', { hasText: 'einen DEA, dessen Zustände' });
    await expect(line).not.toContainText('Die Potenzmengenkonstruktion');
    await line.locator('button[data-block]').click();
    await editing(page).click();
    await field(page).fill('einen DEA mit $2^Q$');
    // Another device confirms the line above: both are one paragraph now.
    const other = (await blocksOf(page, lecture)).find((b) => b.status === 'read');
    await page.evaluate(() => {
      (globalThis as unknown as Record<string, unknown>)['lineAboveRead'] = true;
    });
    const { session } = await core<{ session: string }>(page, 'session.open', {});
    await core(page, 'reading.correct', {
      session,
      page: other?.page,
      anchor: other?.strokes[0],
      text: 'Endliche Automaten.',
    });
    await expect(open(page)).toContainText('Die Potenzmengenkonstruktion');
    await expect(field(page)).toHaveValue('einen DEA mit $2^Q$');
    await expect(field(page)).toBeFocused();
    await field(page).press('Enter');
    await expect(open(page)).toContainText('einen DEA mit');
    await expect(field(page)).toHaveCount(0);
  });

  test('a tap on another block, closing the panel and leaving the lecture keep the text', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    await block(page, 3).click();
    await editing(page).click();
    await field(page).fill('\\delta : Q \\to');
    await block(page, 0).click();
    await expect(field(page)).toHaveCount(0);
    // The closed block says that its text waits.
    await expect(panelOf(page).getByText('Änderung noch nicht gespeichert')).toHaveCount(1);
    await block(page, 3).click();
    await expect(field(page)).toHaveValue('\\delta : Q \\to');
    // Closing the panel, then leaving the lecture and coming back.
    await page.locator('[data-action="view.typeset"]').click();
    await expect(panelOf(page)).toHaveCount(0);
    await page.evaluate((c) => (location.hash = `#/course/${c}`), lecture.course);
    await expect(page.locator('.stage')).toHaveCount(0);
    await page.evaluate(
      (l) => (location.hash = `#/course/${l.course}/lecture/${l.section}`),
      lecture,
    );
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
    await openPanel(page);
    await block(page, 3).click();
    await expect(field(page)).toHaveValue('\\delta : Q \\to');
    // Abbrechen drops it.
    await open(page).locator('[data-action="block.cancel"]').click();
    await expect(panelOf(page).getByText('Änderung noch nicht gespeichert')).toHaveCount(0);
    await editing(page).click();
    await expect(field(page)).toHaveValue('\\delta(q_0, 3) = q_0');
  });
});

test('a source of only white space is not saved (finding 4)', async ({ page }) => {
  const lecture = await openLectureToCheck(page);
  await openPanel(page);
  await firstToCheck(page);
  await editing(page).click();
  await field(page).fill('  ');
  await field(page).press('Enter');
  await expect(open(page).getByText('Das Feld ist leer.')).toBeVisible();
  await expect(field(page)).toBeVisible();
  expect(await corrected(page, lecture)).toEqual([]);
});

test('a drawing offers only "Lesen als…" (finding 5)', async ({ page }) => {
  await openLectureToCheck(page);
  await openPanel(page);
  const drawing = panelOf(page).locator('li.sketch');
  await drawing.locator('button[data-block]').click();
  await expect(drawing.locator('[data-action="block.readAs"]')).toBeVisible();
  await expect(drawing.locator('[data-action="block.edit"]')).toHaveCount(0);
  await page.keyboard.press('e');
  await expect(drawing.getByRole('textbox')).toHaveCount(0);
  // Read as a formula it is a block like any other.
  await drawing.locator('[data-action="block.readAs"]').click();
  await page.getByRole('menuitemradio', { name: 'Formel' }).click();
  await expect(open(page).locator('[data-action="block.edit"]')).toBeVisible();
});

test.describe('a correction that fails (findings 7, 12)', () => {
  test('says so, and that it was not saved, whatever the reason', async ({ page }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    await firstToCheck(page);
    await refuseLate(page, 'reading.correct', 0);
    await open(page).locator('[data-action="block.alt"]').first().click();
    await expect(
      open(page).getByText('Die Korrektur ließ sich nicht speichern. Versuche es erneut.'),
    ).toBeVisible();
  });

  for (const [what, op, action] of [
    ['an alternative', 'reading.correct', 'block.alt'],
    ['a confirmation', 'reading.accept', 'block.confirm'],
  ] as const) {
    test(`${what} writes its message only once the pen is up`, async ({ page, browserName }) => {
      test.skip(browserName !== 'chromium', 'pen input through CDP');
      await openLectureToCheck(page);
      await openPanel(page);
      await firstToCheck(page);
      const cdp = await page.context().newCDPSession(page);
      const stage = await page.locator('.stage').boundingBox();
      if (!stage) throw new Error('no stage');
      await probe(page);
      await refuseLate(page, op, 400);
      await open(page).locator(`[data-action="${action}"]`).first().click();
      await hold(page, cdp, stage.x + 60, stage.y + stage.height - 80, 900);
      expect(await mutations(page)).toEqual([]);
      await expect(open(page).locator('[role="alert"]')).toBeVisible();
    });
  }
});

test('"Erneut lesen" that fails says so (finding 19)', async ({ page }) => {
  await openLectureToCheck(page);
  await page.evaluate((name) => {
    const api = (globalThis as unknown as Record<string, Mock>)[name];
    if (!api) throw new Error('no mock');
    const call = api.call.bind(api);
    api.call = async (op, args) => {
      const answer = await call(op, args);
      if (op === 'typeset.get') {
        const b = (answer as { blocks: { status: string; content: object }[] }).blocks[1];
        if (b) Object.assign(b, { status: 'unreadable', content: { kind: 'ink' } });
      }
      return answer;
    };
  }, mockOf);
  await openPanel(page);
  await block(page, 1).click();
  await refuseLate(page, 'reading.retry', 0);
  await open(page).locator('[data-action="block.retry"]').click();
  await expect(
    open(page).getByText('Der Block ließ sich nicht neu lesen. Versuche es erneut.'),
  ).toBeVisible();
});

test('the offer of the same fix goes with the correction it belongs to (finding 18)', async ({
  page,
}) => {
  const lecture = await openLectureToCheck(page);
  await openPanel(page);
  const before = await toCheckOf(page, lecture);
  const shared = panelOf(page).locator('li[data-status="uncertain"]', { hasText: '3)' }).first();
  await shared.locator('button[data-block]').click();
  await open(page).locator('[data-action="block.alt"]').first().click();
  const offer = panelOf(page).locator('[data-action="block.sameFix"]');
  await expect(offer).toBeVisible();
  await page.keyboard.press('Control+z');
  await expect.poll(() => toCheckOf(page, lecture)).toBe(before);
  await expect(offer).toHaveCount(0);
});

test('the mark on the page goes when its block is gone (finding 15)', async ({ page }) => {
  const lecture = await openLectureToCheck(page);
  await openPanel(page);
  await block(page, 2).click();
  await expect(page.locator('.mark')).toBeVisible();
  // Its strokes are erased on another device; the course tells of the change.
  const [first, , gone] = await blocksOf(page, lecture);
  await page.evaluate(
    ([name, key]) => {
      const api = (globalThis as unknown as Record<string, Mock>)[name as string];
      if (!api) throw new Error('no mock');
      const call = api.call.bind(api);
      api.call = async (op, args) => {
        const answer = await call(op, args);
        if (op !== 'typeset.get') return answer;
        const doc = answer as { blocks: { key: string }[] };
        return { ...doc, blocks: doc.blocks.filter((b) => b.key !== key) };
      };
    },
    [mockOf, gone?.key] as const,
  );
  const { session } = await core<{ session: string }>(page, 'session.open', {});
  await core(page, 'reading.correct', {
    session,
    page: first?.page,
    anchor: first?.strokes[0],
    text: 'Endliche Automaten.',
  });
  await expect(page.locator('.mark')).toHaveCount(0, { timeout: 5000 });
  await expect(open(page)).toHaveCount(0);
});

test('code is read and written as code (finding 11)', async ({ page }) => {
  const lecture = await openLectureToCheck(page);
  await openPanel(page);
  await block(page, 4).click();
  await open(page).locator('[data-action="block.readAs"]').click();
  await page.getByRole('menuitemradio', { name: 'Code' }).click();
  await editing(page).click();
  await field(page).fill('for f in *; do\n  echo $f\ndone');
  await field(page).press('Enter');
  await expect(field(page)).toHaveCount(0);
  const code = open(page).locator('.reading');
  await expect(code.locator('.katex')).toHaveCount(0);
  // Three lines, in the code font, with their indentation.
  expect(await code.evaluate((el) => el.textContent)).toBe('for f in *; do\n  echo $f\ndone');
  const { lines, family } = await code.evaluate((el) => ({
    lines: new Set([...el.getClientRects()].map((r) => Math.round(r.top))).size,
    family: getComputedStyle(el).fontFamily,
  }));
  expect(lines).toBe(3);
  expect(family).toContain('Mono');
  expect(JSON.stringify((await blocksOf(page, lecture))[4]?.content)).toContain('echo $f');
});

test('a dollar sign written \\$ shows as one, in the preview and once saved (finding 10)', async ({
  page,
}) => {
  await openLectureToCheck(page);
  await openPanel(page);
  await block(page, 4).click();
  await editing(page).click();
  await field(page).fill('kostet 5 \\$ und $x$');
  await expect(open(page).getByRole('group', { name: 'Vorschau' })).toContainText('kostet 5 $ und');
  await field(page).press('Enter');
  await expect(field(page)).toHaveCount(0);
  await expect(open(page).locator('.reading')).toContainText('kostet 5 $ und');
  // The field shows it as it was written.
  await editing(page).click();
  await expect(field(page)).toHaveValue('kostet 5 \\$ und $x$');
});

test('the ink crops follow the theme (finding 16)', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await openLectureToCheck(page, 'mock=no-reader');
  await openPanel(page);
  const canvas = panelOf(page).locator('canvas.crop').first();
  await expect(canvas).toHaveAttribute('data-painted', '');
  const paper = () =>
    canvas.evaluate((el: HTMLCanvasElement) => {
      const [r = 0, g = 0, b = 0] = el.getContext('2d')?.getImageData(1, 1, 1, 1).data ?? [];
      return (r + g + b) / 3;
    });
  expect(await paper()).toBeGreaterThan(200);
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect.poll(paper).toBeLessThan(100);
});

/** What a closed entry of the check list says about its decision. */
const saidBy = (page: Page, text: string) =>
  panelOf(page).locator('ul.blocks > li:not(.expanded)', { hasText: text });

/** Whether the whole of `el` is inside the part of the panel that scrolls. */
const inPanel = (el: ReturnType<typeof open>) =>
  el.evaluate((node) => {
    const box = node.getBoundingClientRect();
    const view = node.closest('.scroll')?.getBoundingClientRect();
    return view !== undefined && box.top >= view.top - 1 && box.bottom <= view.bottom + 1;
  });

test.describe('the second rating of 23 December 2026', () => {
  test('beside the page an entry for three places shows the two the page does not mark', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    await firstToCheck(page);
    await expect(open(page).locator('.where')).toContainText('3×');
    const crops = open(page).locator('.source canvas.crop');
    await expect(crops).toHaveCount(2);
    for (const crop of await crops.all()) await expect(crop).toHaveAttribute('data-painted', '');
    // Also while the source is edited: it is saved for all three, and says so.
    await editing(page).click();
    await expect(crops).toHaveCount(2);
    await expect(open(page).locator('.where')).toHaveCount(2);
    await expect(open(page).locator('.edit .where')).toContainText('Seiten 1, 2');
    await expect(open(page).locator('.edit .where')).toContainText('3×');
    await field(page).press('Escape');
    // An entry with one place has it marked on the page and shows no second picture of it.
    await block(page, 1).click();
    await expect(open(page).locator('.where')).not.toContainText('×');
    await expect(open(page).locator('.source')).toHaveCount(0);
  });

  for (const [width, height, places] of [
    [412, 915, 3],
    [800, 1280, 2],
    [1280, 800, 2],
  ] as const) {
    test(`${width} × ${height}: the handwriting of several places leaves "Stimmt so" and the other readings in view`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height });
      await openLectureToCheck(page);
      await openPanel(page);
      await firstToCheck(page);
      await expect(open(page).locator('.source canvas.crop')).toHaveCount(places);
      await expect.poll(() => inPanel(open(page).locator('.face'))).toBe(true);
      expect(await inPanel(open(page).locator('[data-action="block.confirm"]'))).toBe(true);
      expect(await inPanel(open(page).locator('[data-action="block.alt"]').first())).toBe(true);
    });
  }

  test('a decision goes on to the next open entry, with the focus, until none is left', async ({
    page,
  }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    await firstToCheck(page);
    const entries = panelOf(page).locator('ul.blocks > li');
    const count = await entries.count();
    // Beside it the next one waits: it opens, and the decided one is one line.
    await page.keyboard.press('1');
    const decided = saidBy(page, '3 Lesarten korrigiert.');
    await expect(decided).toHaveCount(1);
    await expect(decided.locator('.katex')).toHaveCount(0);
    expect((await decided.boundingBox())?.height).toBeLessThanOrEqual(48);
    await expect(entries.nth(1)).toHaveClass(/expanded/);
    await expect(entries.nth(1).locator('button[data-block]')).toBeFocused();
    await expect(page.locator('.mark')).toBeVisible();
    // The rest one by one, with the keyboard alone.
    for (let n = 1; n < count; n++) {
      await expect(open(page)).toHaveCount(1);
      await expect(entries.nth(n)).toHaveClass(/expanded/);
      await expect(entries.nth(n).locator('button[data-block]')).toBeFocused();
      await expect.poll(() => inPanel(open(page))).toBe(true);
      await page.waitForTimeout(650);
      const left = await toCheckOf(page, lecture);
      await open(page).locator('[data-action="block.confirm"]').focus();
      await page.keyboard.press('Enter');
      await expect.poll(() => toCheckOf(page, lecture)).toBe(left - 1);
    }
    await expect(open(page)).toHaveCount(0);
    await expect(page.locator('.mark')).toHaveCount(0);
    await expect(saidBy(page, 'Lesart bestätigt.')).toHaveCount(count - 1);
    await expect(panelOf(page).getByText('Nichts mehr zu prüfen.')).toBeInViewport();
    await expect(entries.nth(count - 1).locator('button[data-block]')).toBeFocused();
  });

  test('Rückgängig brings the decided entry back open', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    await panelOf(page).locator('[data-action="typeset.check"]').click();
    const entries = panelOf(page).locator('ul.blocks > li');
    await block(page, 1).click();
    await open(page).locator('[data-action="block.confirm"]').click();
    await expect(entries.nth(2)).toHaveClass(/expanded/);
    await expect(saidBy(page, 'Lesart bestätigt.')).toHaveCount(1);
    await page.keyboard.press('Control+z');
    await expect.poll(() => toCheckOf(page, lecture)).toBe(before);
    await expect(saidBy(page, 'Lesart bestätigt.')).toHaveCount(0);
    await expect(open(page)).toHaveCount(1);
    await expect(entries.nth(1)).toHaveClass(/expanded/);
    await expect(open(page).locator('[data-action="block.confirm"]')).toBeVisible();
    await expect(open(page).locator('button[data-block]')).toBeFocused();
  });

  test('a decision for three places comes back step by step, open each time', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    await firstToCheck(page);
    await page.keyboard.press('1');
    await expect(saidBy(page, '3 Lesarten korrigiert.')).toHaveCount(1);
    // The core's step for the two others, then the one that was tapped.
    await page.keyboard.press('Control+z');
    await expect(open(page).locator('.where')).toContainText('2×');
    await expect(saidBy(page, 'Lesart korrigiert.')).toHaveCount(1);
    await page.keyboard.press('Control+z');
    await expect(open(page).locator('.where')).toContainText('3×');
    await expect(open(page)).toHaveCount(1);
    await expect(panelOf(page).locator('ul.blocks')).not.toContainText('korrigiert');
    expect(await toCheckOf(page, lecture)).toBe(before);
  });

  test('in the check list the same fix is offered under the decided entry', async ({ page }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    await firstToCheck(page);
    // Another lecture of the course has the same wrong reading once more.
    await page.evaluate((name) => {
      const api = (globalThis as unknown as Record<string, Mock>)[name];
      if (!api) throw new Error('no mock');
      const call = api.call.bind(api);
      api.call = async (op, args) => {
        const answer = await call(op, args);
        if (op !== 'reading.correct') return answer;
        const done = answer as { same_count: number };
        return { ...done, same_count: done.same_count + 1 };
      };
    }, mockOf);
    await open(page).locator('[data-action="block.alt"]').first().click();
    const decided = saidBy(page, '3 Lesarten korrigiert.');
    const offer = decided.locator('[data-action="block.sameFix"]');
    await expect(offer).toHaveText('Auch die gleiche im Kurs korrigieren');
    await expect(offer).toBeInViewport({ ratio: 1 });
    await expect(panelOf(page).locator('ul.blocks > li').nth(1)).toHaveClass(/expanded/);
    await page.waitForTimeout(700);
    await probe(page);
    await offer.click();
    await expect(offer).toHaveCount(0);
    expect((await calls(page)).map((c) => c.op)).toContain('reading.correct_same');
  });

  // On the phone the sheet covers the bar's undo: the decided entry itself is the way back.
  test('a decided entry opens again and gives the replaced reading back', async ({ page }) => {
    await page.setViewportSize({ width: 412, height: 915 });
    await openLectureToCheck(page);
    await openPanel(page);
    await firstToCheck(page);
    const choices = open(page).locator('[data-action="block.alt"]');
    await expect(open(page).locator('.reading')).toContainText('3');
    await expect(choices.filter({ hasText: '3) = q' })).toHaveCount(0);
    await choices.first().click();
    const decided = saidBy(page, '3 Lesarten korrigiert.');
    await expect(decided).toHaveCount(1);
    await page.waitForTimeout(700);
    await decided.locator('button.face').click();
    await expect(open(page).locator('.where')).toContainText('3×');
    await choices.filter({ hasText: '3) = q' }).click();
    await expect(decided).toHaveCount(1);
  });

  test('a double tap decides one entry of the check list, not two', async ({ page }) => {
    const lecture = await openLectureToCheck(page);
    await openPanel(page);
    const before = await toCheckOf(page, lecture);
    await panelOf(page).locator('[data-action="typeset.check"]').click();
    await block(page, 1).click();
    const box = await open(page).locator('[data-action="block.confirm"]').boundingBox();
    if (!box) throw new Error('no "Stimmt so"');
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    await page.mouse.click(x, y);
    await expect(saidBy(page, 'Lesart bestätigt.')).toHaveCount(1);
    const next = await open(page).getAttribute('data-key');
    // The second tap anywhere in the list that moved on: on the entry that opened, too.
    await page.mouse.click(x, y);
    await open(page).evaluate((el) => {
      for (const id of ['block.confirm', 'block.edit']) {
        el.querySelector<HTMLElement>(`[data-action="${id}"]`)?.click();
      }
    });
    await page.waitForTimeout(300);
    expect(await toCheckOf(page, lecture)).toBe(before - 1);
    await expect(open(page)).toHaveAttribute('data-key', next ?? '');
    await expect(field(page)).toHaveCount(0);
  });

  test('the check list goes on only once the pen is up', async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium', 'pen input through CDP');
    await openLectureToCheck(page);
    await openPanel(page);
    await firstToCheck(page);
    const cdp = await page.context().newCDPSession(page);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await probe(page, { slow: { 'reading.correct': 300 } });
    await open(page).locator('[data-action="block.alt"]').first().click();
    await hold(page, cdp, stage.x + 60, stage.y + stage.height - 80, 900);
    expect(await mutations(page)).toEqual([]);
    await expect(saidBy(page, '3 Lesarten korrigiert.')).toHaveCount(1);
    await expect(panelOf(page).locator('ul.blocks > li').nth(1)).toHaveClass(/expanded/);
  });

  test('outside the check list the decided block stays open', async ({ page }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    const shared = panelOf(page).locator('li[data-status="uncertain"]', { hasText: '3)' }).first();
    const key = await shared.getAttribute('data-key');
    await shared.locator('button[data-block]').click();
    await open(page).locator('[data-action="block.confirm"]').click();
    await expect(open(page).locator('.settled')).toHaveText('Lesart bestätigt.');
    await page.waitForTimeout(700);
    await expect(open(page)).toHaveAttribute('data-key', key ?? '');
  });

  test('"Andere Lesarten" holds the others alone, the replaced one at its end', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    const shared = panelOf(page).locator('li[data-status="uncertain"]', { hasText: '3)' }).first();
    await shared.locator('button[data-block]').click();
    const rows = open(page).locator('[data-action="block.alt"]');
    const tex = (within: ReturnType<typeof open>) =>
      within.locator('annotation').evaluateAll((all) =>
        // The formula alone, without the class of its uncertain part.
        all.map((a) => (a.textContent ?? '').trim().replace(/\\htmlClass\{[\w-]+\}\{(.)\}/g, '$1')),
      );
    const reading = open(page).locator('.reading');
    const [replaced] = await tex(reading);
    const offered = await tex(rows);
    await rows.first().click();
    await expect.poll(() => tex(reading)).toEqual([offered[0]]);
    expect(await tex(rows)).toEqual([...offered.slice(1), replaced]);
    await expect(open(page).getByText('Andere Lesarten')).toBeVisible();
  });

  test('the offer of the same fix stands under what was done, on one line on a phone', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 412, height: 915 });
    await openLectureToCheck(page);
    await openPanel(page);
    const shared = panelOf(page).locator('li[data-status="uncertain"]', { hasText: '3)' }).first();
    await shared.locator('button[data-block]').click();
    await open(page).locator('[data-action="block.alt"]').first().click();
    const offer = open(page).locator('[data-action="block.sameFix"]');
    await expect(offer).toHaveText('Auch 2 gleiche im Kurs korrigieren');
    const box = await offer.boundingBox();
    const said = await open(page).locator('.settled').boundingBox();
    const others = await open(page).locator('.alts').boundingBox();
    expect(box?.height).toBeLessThanOrEqual(48);
    expect(box?.y).toBeGreaterThanOrEqual((said?.y ?? 0) + (said?.height ?? 0));
    expect((box?.y ?? 0) + (box?.height ?? 0)).toBeLessThanOrEqual(others?.y ?? 0);
  });

  test('editing a reading that cannot be set: no line under the ink, no gap, one frame', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 412, height: 915 });
    await openLectureToCheck(page, 'mock=latex-invalid');
    await openPanel(page);
    await firstToCheck(page);
    const frame = () =>
      open(page).evaluate((el) => {
        const { outlineStyle, outlineWidth, outlineColor } = getComputedStyle(el);
        return [outlineStyle, outlineWidth, outlineColor].join(' ');
      });
    const opened = await frame();
    await editing(page).click();
    await field(page).press('Enter');
    const message = open(page).locator('.edit [role="alert"]');
    await expect(message).toBeVisible();
    const lines = await open(page)
      .locator('.source canvas')
      .evaluateAll((all) => all.map((c) => getComputedStyle(c).borderBottomWidth));
    expect(lines).toEqual(['0px']);
    const [said, save] = [
      await message.boundingBox(),
      await open(page).locator('[data-action="block.accept"]').boundingBox(),
    ];
    expect((save?.y ?? 0) - ((said?.y ?? 0) + (said?.height ?? 0))).toBeLessThanOrEqual(12);
    expect(await frame()).toBe(opened);
  });

  test('"Lesen als…" is one choice: one tick, and the words start at the edge', async ({
    page,
  }) => {
    await openLectureToCheck(page);
    await openPanel(page);
    await block(page, 4).click();
    await open(page).locator('[data-action="block.readAs"]').click();
    const menu = page.getByRole('menu', { name: 'Lesen als…' });
    await expect(menu.getByRole('menuitemcheckbox')).toHaveCount(0);
    const kinds = menu.getByRole('menuitemradio');
    await expect(kinds).toHaveCount(9);
    await expect(menu.getByRole('menuitemradio', { checked: true })).toHaveCount(1);
    await expect(menu.locator('svg')).toHaveCount(1);
    const chosen = menu.getByRole('menuitemradio', { checked: true });
    await expect(chosen.locator('svg')).toHaveCount(1);
    const inset = await kinds.first().evaluate((el) => {
      const text = el.querySelector('.text')?.getBoundingClientRect();
      return (text?.left ?? 0) - el.getBoundingClientRect().left;
    });
    expect(inset).toBeLessThanOrEqual(16);
  });

  for (const [width, height, touch] of [
    [800, 1280, true],
    [1920, 1080, true],
    [1280, 800, false],
  ] as const) {
    test(`${width} × ${height}: text, slides, field and the open block share one right edge`, async ({
      browser,
    }) => {
      const context = await browser.newContext({
        locale: 'de-DE',
        viewport: { width, height },
        hasTouch: touch,
        baseURL: test.info().project.use.baseURL ?? '',
      });
      const page = await context.newPage();
      await openLectureToCheck(page);
      await page.evaluate((name) => {
        const api = (globalThis as unknown as Record<string, unknown>)[name] as {
          dropPdf(name: string, bytes: Uint8Array): string;
          demoPdf(pages: number): Uint8Array;
        };
        api.dropPdf('Folien.pdf', api.demoPdf(2));
      }, mockOf);
      await expect(page.locator('.toast')).toContainText('2 Seiten zu Vorlesung', {
        timeout: 15_000,
      });
      await openPanel(page);
      await panelOf(page).locator('li[data-status="uncertain"] button').first().click();
      await editing(page).click();
      const edges = (selector: string) =>
        panelOf(page)
          .locator(selector)
          .first()
          .evaluate((el) => {
            const { left, right } = el.getBoundingClientRect();
            return { left: Math.round(left), right: Math.round(right) };
          });
      const text = await edges('li:not(.expanded) .typeset');
      expect(await edges('canvas.slide')).toEqual(text);
      expect(await edges('textarea')).toEqual(text);
      // The open block grows into the margin on both sides alike.
      const card = await edges('li.expanded');
      expect(card.right - text.right).toBe(text.left - card.left);
      // And the column has the same room on both sides of the panel (its line is on the left).
      const panel = await panelOf(page).boundingBox();
      const room = (panel?.x ?? 0) + (panel?.width ?? 0) - text.right;
      expect(Math.abs(room - (text.left - (panel?.x ?? 0)))).toBeLessThanOrEqual(2);
      await context.close();
    });
  }
});
