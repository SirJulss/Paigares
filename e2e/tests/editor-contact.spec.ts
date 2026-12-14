// A pen contact whose end never arrives (rework of 13 December 2026). WebKitWebDriver's pen
// sends a `pointerdown` and never its `pointerup`; before the fix the editor then waited for the
// lift for good: the stroke was never saved, whatever waited for the pen to lift never ran, and
// leaving the lecture threw the stroke away. Here the pen goes down through CDP and is not
// released. Each test failed before the fix.

import { expect, test, type CDPSession, type Page } from '@playwright/test';
import { core, editorReady, newCourse, pen, placeOf, saved } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

// The pen comes through CDP, which only Chromium has.
test.skip(({ browserName }) => browserName !== 'chromium', 'pen input through CDP');

/** The pen goes down on the page, writes a short line and stays down. */
async function pressAndHold(page: Page, cdp: CDPSession): Promise<void> {
  const stage = await page.locator('.stage').boundingBox();
  if (!stage) throw new Error('no stage');
  const send = pen(cdp);
  const x = stage.x + stage.width * 0.3;
  const y = stage.y + 250;
  await send('mousePressed', x, y);
  for (let i = 1; i <= 4; i++) await send('mouseMoved', x + i * 25, y + (i % 2) * 4);
  // The pen is down: nothing has been sent to the core.
  await page.waitForTimeout(150);
  expect(await saved(page)).toEqual([0]);
}

test('a contact that never lifts is saved when the window loses the focus, and the bar works', async ({
  page,
}) => {
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  await pressAndHold(page, cdp);

  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await expect.poll(() => saved(page)).toEqual([1]);

  // What waits for the pen to lift runs again: Rückgängig takes the stroke back, and the bar
  // shows Wiederholen, which it never does under the pen.
  await page.locator('[data-action="edit.undo"]').click();
  await expect.poll(() => saved(page)).toEqual([0]);
  await expect(page.locator('[data-action="edit.redo"]')).toBeVisible();
});

test('a contact that never lifts is saved when another pointer presses a button of the bar', async ({
  page,
}) => {
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  await pressAndHold(page, cdp);

  // The mouse: another pointer, so the pen cannot still be writing.
  await page.locator('[data-action="tool.eraser"]').click();
  await expect.poll(() => saved(page)).toEqual([1]);
  await expect(page.locator('[data-action="tool.eraser"]')).toHaveAttribute('aria-pressed', 'true');
});

test('leaving the lecture with a contact still open saves its stroke', async ({ page }) => {
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const place = placeOf(page);
  await editorReady(page);
  await pressAndHold(page, cdp);

  await page.keyboard.press('Alt+ArrowLeft');
  await expect(page).toHaveURL(new RegExp(`#/course/${place.course}$`));
  await expect
    .poll(async () => {
      const list = await core<{ pages: { strokes: number }[] }>(page, 'page.list', place);
      return list.pages.map((p) => p.strokes);
    })
    .toEqual([1]);
});

// Found with review finding core-1 of 13 December 2026. The stroke of such a contact is sent
// after the editor has gone, and a stroke that makes its page has to say where the page belongs
// (`new_page`). The editor read that from its properties, which no longer name a lecture once
// the route has changed: the core refused the stroke and it was lost.
test('leaving the lecture with a contact still open on a new page saves its stroke', async ({
  page,
}) => {
  const cdp = await page.context().newCDPSession(page);
  await newCourse(page);
  const place = placeOf(page);
  await editorReady(page);
  const stage = await page.locator('.stage').boundingBox();
  if (!stage) throw new Error('no stage');
  // The empty page after page 1: it comes into being with its first stroke.
  await page.mouse.move(stage.x + stage.width * 0.3, stage.y + 300);
  await page.mouse.wheel(0, stage.width * 1.45);
  await page.waitForTimeout(300);
  await pressAndHold(page, cdp);

  await page.keyboard.press('Alt+ArrowLeft');
  await expect(page).toHaveURL(new RegExp(`#/course/${place.course}$`));
  await expect
    .poll(async () => {
      const list = await core<{ pages: { strokes: number }[] }>(page, 'page.list', place);
      return list.pages.map((p) => p.strokes);
    })
    .toEqual([0, 1]);
});
