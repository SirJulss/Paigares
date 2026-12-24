// Correcting where the reading is wrong (docs/screens/latex-panel.md, "Correcting a reading"): a
// tap on a word or a sign of the Reinschrift, and "LaTeX bearbeiten" opens with it selected; two
// quick taps go there at once.

import { expect, test, type Locator, type Page } from '@playwright/test';
import { blocksOf, openLectureToCheck, openPanel, panelOf } from './typeset-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

/** The middle of the glyph `char`, the `nth` of its kind in the block's drawn reading. */
function glyph(block: Locator, char: string, nth = 0): Promise<{ x: number; y: number }> {
  return block.locator('button[data-block]').evaluate(
    (face, { char, nth }) => {
      const walk = document.createTreeWalker(face, NodeFilter.SHOW_TEXT);
      const range = document.createRange();
      for (let left = nth; walk.nextNode();) {
        const node = walk.currentNode as Text;
        if (node.parentElement?.closest('.katex-mathml, .visually-hidden, .run-in')) continue;
        for (let i = node.data.indexOf(char); i >= 0; i = node.data.indexOf(char, i + 1)) {
          if (left-- > 0) continue;
          range.setStart(node, i);
          range.setEnd(node, i + char.length);
          const r = range.getBoundingClientRect();
          return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
        }
      }
      throw new Error(`no ${char} in ${face.textContent}`);
    },
    { char, nth },
  );
}

const field = (page: Page) => panelOf(page).getByRole('textbox');
const selected = (page: Page) =>
  field(page).evaluate((el: HTMLTextAreaElement) => {
    const { value, selectionStart: a, selectionEnd: b } = el;
    return [value.slice(0, a), value.slice(a, b)];
  });

/** The block that holds `text`, wherever its line stands. */
const blockWith = (page: Page, text: string) =>
  panelOf(page).locator('li.block', { hasText: text }).first();

/** Puts a source of its own into a block, so the test knows what is drawn. */
async function write(page: Page, block: Locator, source: string) {
  await block.locator('button[data-block]').click();
  await block.locator('[data-action="block.edit"]').click();
  await field(page).fill(source);
  await field(page).press('Enter');
  await expect(field(page)).toHaveCount(0);
  await page.waitForTimeout(700); // A block that was just decided takes no input for 600 ms.
  await page.keyboard.press('Escape');
  await expect(panelOf(page).locator('[data-action="block.edit"]')).toHaveCount(0);
}

test('a tap on a sign of a formula leads LaTeX bearbeiten to it', async ({ page }) => {
  await openLectureToCheck(page);
  await openPanel(page);
  const block = panelOf(page).locator('li.block.math').first();
  await write(
    page,
    block,
    String.raw`\hat{\delta}(q_0, wa) = \sum_{i=1}^{n} \frac{q_i}{2} \le 10 - \delta(q, w)`,
  );
  for (const [char, nth, before, token] of [
    ['q', 1, String.raw`\hat{\delta}(q_0, wa) = \sum_{i=1}^{n} \frac{`, 'q'],
    ['δ', 1, String.raw`\hat{\delta}(q_0, wa) = \sum_{i=1}^{n} \frac{q_i}{2} \le 10 - `, '\\delta'],
    ['δ', 0, String.raw`\hat{`, '\\delta'],
    ['0', 0, String.raw`\hat{\delta}(q_`, '0'],
    ['∑', 0, String.raw`\hat{\delta}(q_0, wa) = `, '\\sum'],
    ['≤', 0, String.raw`\hat{\delta}(q_0, wa) = \sum_{i=1}^{n} \frac{q_i}{2} `, '\\le'],
    ['−', 0, String.raw`\hat{\delta}(q_0, wa) = \sum_{i=1}^{n} \frac{q_i}{2} \le 10 `, '-'],
  ] as const) {
    const at = await glyph(block, char, nth);
    await page.mouse.click(at.x, at.y);
    await block.locator('[data-action="block.edit"]').click();
    await expect(field(page)).toBeFocused();
    expect(await selected(page), `${char} ${nth}`).toEqual([before, token]);
    // Out of the field, then out of the block; the next tap is one of its own.
    await field(page).press('Escape');
    await expect(block.locator('button[data-block]')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(block.locator('[data-action="block.edit"]')).toHaveCount(0);
    await page.waitForTimeout(600);
  }
});

test('two taps on a word write over it', async ({ page }) => {
  await openLectureToCheck(page);
  await openPanel(page);
  const block = panelOf(page).locator('li.block.paragraph, li.block.definition').first();
  await write(page, block, String.raw`Für $q_0$ kostet das größte Wort \$5, sagt $M$ zweimal.`);
  const after = blockWith(page, 'größte');
  const word = await glyph(after, 'größte');
  await page.mouse.dblclick(word.x, word.y);
  await expect(field(page)).toBeFocused();
  expect(await selected(page)).toEqual(['Für $q_0$ kostet das ', 'größte']);
  await page.keyboard.type('kleinste');
  await field(page).press('Enter');
  await expect(blockWith(page, 'kleinste')).toBeVisible();
  await page.waitForTimeout(700);
  // Behind an escaped dollar sign and between two formulas, and in the second formula.
  for (const [char, before, token] of [
    ['sagt', String.raw`Für $q_0$ kostet das kleinste Wort \$5, `, 'sagt'],
    ['$', 'Für $q_0$ kostet das kleinste Wort ', String.raw`\$`],
    ['M', String.raw`Für $q_0$ kostet das kleinste Wort \$5, sagt $`, 'M'],
  ] as const) {
    const at = await glyph(blockWith(page, 'kleinste'), char);
    await page.mouse.dblclick(at.x, at.y);
    await expect(field(page)).toBeFocused();
    expect(await selected(page), char).toEqual([before, token]);
    await field(page).press('Escape');
    await page.waitForTimeout(600);
  }
});

test('a key, or a tap beside the text, opens the field with the caret at the end', async ({
  page,
}) => {
  await openLectureToCheck(page);
  await openPanel(page);
  const block = panelOf(page).locator('li.block.math').first();
  const face = block.locator('button[data-block]');
  const box = await face.boundingBox();
  await page.mouse.click((box?.x ?? 0) + 4, (box?.y ?? 0) + (box?.height ?? 0) / 2);
  await block.locator('[data-action="block.edit"]').click();
  const source = await field(page).inputValue();
  expect(await selected(page)).toEqual([source, '']);
  await field(page).press('Escape');
  await face.press('e');
  await expect(field(page)).toBeFocused();
  expect(await selected(page)).toEqual([source, '']);
});

test('two taps mean the block they began on, whatever moves under the finger', async ({ page }) => {
  const lecture = await openLectureToCheck(page);
  await openPanel(page);
  const blocks = panelOf(page).locator('li.block');
  const before = (await blocksOf(page, lecture)).map((b) => JSON.stringify(b.content));
  // The first tap closes the open block above, and everything under it moves up: the second one
  // lands on another reading, on "Lesen als…" or on the next block.
  for (const [open, target] of [
    [2, 3],
    [2, 4],
    [3, 4],
    [6, 7],
  ] as const) {
    await blocks.nth(open).locator('button[data-block]').click();
    await expect(blocks.nth(open)).toHaveClass(/expanded/);
    const face = blocks.nth(target).locator('button[data-block]');
    const key = await face.getAttribute('data-block');
    await face.scrollIntoViewIfNeeded();
    const box = await face.boundingBox();
    if (!box) throw new Error('the block is drawn');
    await page.waitForTimeout(600);
    const [x, y] = [box.x + 24, box.y + box.height / 2];
    await page.mouse.click(x, y);
    await page.waitForTimeout(180);
    await page.mouse.click(x, y);
    await expect(field(page), `${open} to ${target}`).toBeFocused();
    await expect(page.locator('li.block.editing button[data-block]')).toHaveAttribute(
      'data-block',
      key ?? '',
    );
    await field(page).press('Escape');
    await page.keyboard.press('Escape');
    await page.waitForTimeout(600);
  }
  expect((await blocksOf(page, lecture)).map((b) => JSON.stringify(b.content))).toEqual(before);
});

test('two taps work in Vollbild, where the handwriting opens above the reading', async ({
  page,
}) => {
  await openLectureToCheck(page);
  await openPanel(page);
  await page.keyboard.press('f');
  const face = panelOf(page).locator('li.block.paragraph button[data-block]').first();
  await page.waitForTimeout(400);
  const box = await face.boundingBox();
  if (!box) throw new Error('the block is drawn');
  const [x, y] = [box.x + 30, box.y + box.height / 2];
  await page.mouse.click(x, y);
  await page.waitForTimeout(180);
  await page.mouse.click(x, y);
  await expect(field(page)).toBeFocused();
  expect((await selected(page))[1]).not.toBe('');
});

test('a root, a fraction bar and a tall brace select nothing, never their neighbour', async ({
  page,
}) => {
  await openLectureToCheck(page);
  await openPanel(page);
  const block = panelOf(page).locator('li.block.math').first();
  const source = String.raw`\sqrt{x + 1} = \frac{a + b}{c + d} \begin{pmatrix} 1 \\ 2 \\ 3 \\ 4 \end{pmatrix}`;
  await write(page, block, source);
  const face = block.locator('button[data-block]');
  for (const what of ['root', 'bar', 'brace'] as const) {
    const at = await face.evaluate((el, what) => {
      const pick = { root: '.sqrt .hide-tail', bar: '.frac-line', brace: '.delimsizing' }[what];
      const r = el.querySelector(pick)?.getBoundingClientRect();
      if (!r) throw new Error(what);
      return what === 'root'
        ? { x: r.x + 7, y: r.y + r.height / 2 }
        : { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    }, what);
    await page.mouse.click(at.x, at.y);
    await block.locator('[data-action="block.edit"]').click();
    expect(await selected(page), what).toEqual([source, '']);
    await field(page).press('Escape');
    await page.keyboard.press('Escape');
    await page.waitForTimeout(600);
  }
});

test('the selected place of a long source is in view', async ({ page }) => {
  await openLectureToCheck(page);
  await openPanel(page);
  const block = panelOf(page).locator('li.block.math').first();
  const rows = Array.from(
    { length: 18 },
    (_, i) => String.raw`x_{${i}} &= ${i === 1 ? '\\zeta' : 'y'}`,
  );
  await write(page, block, `\\begin{aligned}\n${rows.join(' \\\\\n')}\n\\end{aligned}`);
  const at = await glyph(block, 'ζ');
  await page.mouse.click(at.x, at.y);
  await block.locator('[data-action="block.edit"]').click();
  expect((await selected(page))[1]).toBe('\\zeta');
  // Line 3 of 20: the field is scrolled to its start, not to its end.
  expect(await field(page).evaluate((el) => el.scrollHeight - el.clientHeight)).toBeGreaterThan(50);
  expect(await field(page).evaluate((el) => el.scrollTop)).toBeLessThan(20);
});
