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
    await firstToCheck(page);
    const box = await open(page).locator('[data-action="block.alt"]').first().boundingBox();
    if (!box) throw new Error('no alternative');
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    await page.mouse.click(x, y);
    await expect.poll(() => toCheckOf(page, lecture)).toBeLessThan(before);
    await page.waitForTimeout(150);
    await page.mouse.click(x, y);
    await page.waitForTimeout(900);
    // A third tap much later finds the reading it chose there, never the one it replaced.
    await page.mouse.click(x, y);
    await page.waitForTimeout(300);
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
  await page.getByRole('menuitemcheckbox', { name: 'Formel' }).click();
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
  const shared = panelOf(page).locator('li[data-status="uncertain"]', { hasText: '3' }).first();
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
  await page.getByRole('menuitemcheckbox', { name: 'Code' }).click();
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
