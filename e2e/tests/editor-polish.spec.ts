// Fresh beauty round of 13 December 2026, loop 0 of the editor: on expanded the course name in
// ‹ pushed the pens (M targets) to a different x in every course. The way back now has a fixed
// width and truncates the name, so the Stift starts at the same x whatever the course is called.

import { expect, test, type Browser, type Page } from '@playwright/test';
import { editorReady } from './editor-probe';

test.use({ locale: 'de-DE' });

/** Opens a fresh course called `name` and returns where the Stift starts. */
async function penStart(
  browser: Browser,
  baseURL: string,
  name: string,
  viewport = { width: 1280, height: 800 },
): Promise<number> {
  const page = await browser.newPage({ baseURL, locale: 'de-DE', viewport });
  await page.goto('/');
  await page.getByRole('button', { name: 'Kurs anlegen' }).click();
  await page.getByLabel('Name des Kurses').fill(name);
  await page.getByLabel('Name des Kurses').press('Enter');
  await editorReady(page);
  await expect(page.locator('.back-named')).toBeVisible();
  const box = await page.locator('[data-action="pen.main"]').boundingBox();
  await page.close();
  if (!box) throw new Error('no Stift');
  return box.x;
}

test('the Stift starts at the same x in a short and a long course name at 1280x800', async ({
  browser,
  baseURL,
}) => {
  const base = baseURL ?? '';
  const short = await penStart(browser, base, 'ThI');
  const long = await penStart(browser, base, 'Theoretische Informatik und Logik für Lehramt');
  expect(Math.abs(short - long)).toBeLessThanOrEqual(0.5);
});

// Round of 23 December 2026: with the tools in place, "Interkulturelle Kommu…" stood cut beside an
// empty bar. A longer name takes a second line in the same width.
test('a long course name shows whole in the bar, on two lines', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto('/');
  await page.getByRole('button', { name: 'Kurs anlegen' }).click();
  await page.getByLabel('Name des Kurses').fill('Interkulturelle Kommunikation');
  await page.getByLabel('Name des Kurses').press('Enter');
  await editorReady(page);
  const name = page.locator('.back-named .course-name');
  const cut = await name.evaluate(
    (el) => el.scrollWidth > el.clientWidth || el.scrollHeight > el.clientHeight,
  );
  expect(cut).toBe(false);
  // Inside the bar.
  const [text, bar] = [
    await name.boundingBox(),
    await page.locator('.bar[role="toolbar"]').boundingBox(),
  ];
  if (!text || !bar) throw new Error('no name');
  expect(text.y).toBeGreaterThanOrEqual(bar.y);
  expect(text.y + text.height).toBeLessThanOrEqual(bar.y + bar.height);
});

// The landscape pen tablet (1280x800, acceptance criterion 7): with touch or pen present every bar
// target is 48 px (--size-target under any-pointer: coarse); with a mouse only it is 40 px.
for (const touch of [true, false]) {
  test(`the bar targets are ${touch ? 48 : 40} px at 1280x800 ${touch ? 'with' : 'without'} touch`, async ({
    browser,
    baseURL,
  }) => {
    const page = await browser.newPage({
      baseURL: baseURL ?? '',
      locale: 'de-DE',
      viewport: { width: 1280, height: 800 },
      hasTouch: touch,
    });
    await page.goto('/');
    await page.getByRole('button', { name: 'Kurs anlegen' }).click();
    await page.getByLabel('Name des Kurses').fill('Analysis');
    await page.getByLabel('Name des Kurses').press('Enter');
    await editorReady(page);
    const sizes = await page
      .locator('.bar [data-place="bar"]:not(.back-named)')
      .evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().height)));
    await page.close();
    expect(sizes.length).toBeGreaterThanOrEqual(6);
    expect(new Set(sizes)).toEqual(new Set([touch ? 48 : 40]));
  });
}

// Loop 1 of the fresh round: the upright tablet (800x1280) showed only ‹, so the editor did not
// say which course it belongs to. The plan's tablet bar reads "[‹ ThI]": the name now shows on
// medium too, in the same fixed width, so the pens keep their x in every course.
test('the Stift starts at the same x in a short and a long course name at 800x1280', async ({
  browser,
  baseURL,
}) => {
  const base = baseURL ?? '';
  const viewport = { width: 800, height: 1280 };
  const short = await penStart(browser, base, 'ThI', viewport);
  const long = await penStart(browser, base, 'Theoretische Informatik und Logik', viewport);
  expect(Math.abs(short - long)).toBeLessThanOrEqual(0.5);
});

test('the bar does not overflow at the narrowest medium width with touch', async ({
  browser,
  baseURL,
}) => {
  const page = await browser.newPage({
    baseURL: baseURL ?? '',
    locale: 'de-DE',
    viewport: { width: 600, height: 960 },
    hasTouch: true,
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'Kurs anlegen' }).click();
  await page.getByLabel('Name des Kurses').fill('Theoretische Informatik');
  await page.getByLabel('Name des Kurses').press('Enter');
  await editorReady(page);
  const bar = page.getByRole('toolbar', { name: 'Werkzeuge' });
  const fits = await bar.evaluate((el) => el.scrollWidth <= el.clientWidth);
  const more = await page.locator('[data-action="more.open"]').boundingBox();
  await page.close();
  expect(fits).toBe(true);
  expect((more?.x ?? 0) + (more?.width ?? 0)).toBeLessThanOrEqual(600);
});

test.describe('phone, 412x915 with touch', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true });

  async function openLecture(page: Page) {
    await page.goto('/?mock=demo');
    await page.locator('.screen-row').first().click();
    await page
      .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
      .first()
      .click();
    await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
  }

  // Loop 1: below a selection in the upper half the selection toolbar sat at y ≈ 205 of 915.
  test('the selection toolbar docks just above the bottom bar', async ({ page }) => {
    await openLecture(page);
    await page.locator('[data-action="more.open"]').click();
    await page.getByRole('menu').locator('[data-action="tool.lasso"]').click();
    const box = await page.locator('.stage').boundingBox();
    if (!box) throw new Error('no stage');
    const at = (fx: number, fy: number) =>
      [box.x + fx * box.width, box.y + fy * box.width] as const;
    const start = at(0.06, 0.08);
    await page.mouse.move(...start);
    await page.mouse.down();
    for (const p of [at(0.62, 0.08), at(0.62, 0.4), at(0.06, 0.4), start]) {
      await page.mouse.move(...p, { steps: 6 });
    }
    await page.mouse.up();
    const selection = await page.locator('.selection[role="toolbar"]').boundingBox();
    const bar = await page.getByRole('toolbar', { name: 'Werkzeuge' }).boundingBox();
    if (!selection || !bar) throw new Error('no bars');
    const gap = bar.y - (selection.y + selection.height);
    expect(gap).toBeGreaterThanOrEqual(0);
    expect(gap).toBeLessThanOrEqual(16);
  });

  // Loop 1: on touch nothing hovers, so an icon control could not say its name.
  test('a long press shows the name of ⋮ and the lift does not open it', async ({ page }) => {
    await openLecture(page);
    const more = page.locator('[data-action="more.open"]');
    const tip = page.locator('.wrap:has([data-action="more.open"]) .tooltip');
    await expect(tip).toBeHidden();
    const touch = { pointerType: 'touch', isPrimary: true, bubbles: true, pointerId: 7 };
    await more.dispatchEvent('pointerdown', touch);
    await page.waitForTimeout(700);
    await expect(tip).toBeVisible();
    await expect(tip).toHaveText('Mehr');
    await more.dispatchEvent('pointerup', touch);
    await more.dispatchEvent('click');
    await expect(tip).toBeHidden();
    await expect(page.getByRole('menu')).toHaveCount(0);
    // A tap still opens it at once.
    await more.dispatchEvent('pointerdown', touch);
    await more.dispatchEvent('pointerup', touch);
    await more.dispatchEvent('click');
    await expect(page.getByRole('menu')).toBeVisible();
  });
});

// Loop 1: "Farbe Tinte" read as two headings, and "Radiert" over its choices read as a past
// participle. Bar round of 20 December 2026: the colour's name returns at the label's end, muted,
// the way Breite shows its width, so it reads as the value and not as a second heading.
test('the pen and eraser popovers head their choices plainly', async ({ page }) => {
  await page.goto('/?mock=demo');
  await page.locator('.screen-row').first().click();
  await page
    .getByRole('link', { name: /^Seite \d+ von Vorlesung \d+$/ })
    .first()
    .click();
  await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false');
  await page.locator('[data-action="pen.main"]').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.locator('.colour legend > span').first()).toHaveText('Farbe');
  await expect(dialog.locator('.colour legend .value')).toHaveText('Tinte');
  await page.keyboard.press('Escape');
  await page.locator('[data-action="tool.eraser"]').click();
  await page.locator('[data-action="tool.eraser"]').click();
  await expect(page.getByRole('dialog').getByText('Radierart', { exact: true })).toBeVisible();
});
