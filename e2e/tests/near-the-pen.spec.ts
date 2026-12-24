// What the owner's first test on R1 found about the pen that is only near the screen
// (24 December 2026): fingers did nothing next to it, neither a pinch nor a button, and the
// mouse cursor lay over its tip. Each test failed before the fix.

import { expect, test, type CDPSession, type Page } from '@playwright/test';
import { editorReady, newCourse } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 }, hasTouch: true });

// Pen and fingers come through CDP, which only Chromium has.
test.skip(({ browserName }) => browserName !== 'chromium', 'pen and fingers through CDP');

interface Point {
  x: number;
  y: number;
}

async function touch(cdp: CDPSession, type: string, points: Point[]): Promise<void> {
  await cdp.send('Input.dispatchTouchEvent', {
    type: type as 'touchStart',
    touchPoints: points.map((p, id) => ({ ...p, id })),
  });
}

/** The pen over (x, y), not touching. */
const hover = (cdp: CDPSession, x: number, y: number) =>
  cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x,
    y,
    pointerType: 'pen',
    button: 'none',
    buttons: 0,
  });

const sheetWidth = (page: Page) =>
  page.evaluate(() => document.querySelector('[data-sheet]')?.getBoundingClientRect().width ?? 0);

/** The lecture with a pen that hovers over the middle of the page. */
async function hovering(page: Page): Promise<{ cdp: CDPSession; at: Point }> {
  await newCourse(page);
  await editorReady(page);
  const cdp = await page.context().newCDPSession(page);
  const at = { x: 560, y: 380 };
  await hover(cdp, at.x, at.y);
  return { cdp, at };
}

test('two fingers next to a hovering pen zoom the page', async ({ page }) => {
  const { cdp, at } = await hovering(page);
  const before = await sheetWidth(page);
  const fingers = (d: number) => [
    { x: at.x + 60 - d, y: at.y + 90 },
    { x: at.x + 60 + d, y: at.y + 90 },
  ];
  await touch(cdp, 'touchStart', fingers(40));
  for (let d = 50; d <= 140; d += 10) await touch(cdp, 'touchMove', fingers(d));
  await touch(cdp, 'touchEnd', []);
  await expect.poll(() => sheetWidth(page)).toBeGreaterThan(before * 1.3);
});

test('a finger presses the buttons of the bar while the pen hovers over it', async ({ page }) => {
  const { cdp } = await hovering(page);
  const eraser = page.locator('[data-action="tool.eraser"]');
  const box = await eraser.boundingBox();
  if (!box) throw new Error('no eraser');
  const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  // The pen is held right above the button: the finger lands where a writing hand would rest.
  await hover(cdp, at.x - 10, at.y - 5);
  await touch(cdp, 'touchStart', [at]);
  await touch(cdp, 'touchEnd', []);
  await expect(eraser).toHaveAttribute('aria-pressed', 'true');
});

test('the mouse cursor goes with the pen and comes back with the mouse', async ({ page }) => {
  await newCourse(page);
  await editorReady(page);
  const cursor = () =>
    page
      .locator('[data-action="tool.eraser"]')
      .evaluate((el) => [getComputedStyle(el).cursor, getComputedStyle(document.body).cursor]);
  await page.mouse.move(500, 300);
  expect(await cursor()).not.toContain('none');
  const cdp = await page.context().newCDPSession(page);
  await hover(cdp, 600, 400);
  await expect.poll(cursor).toEqual(['none', 'none']);
  // The mouse that lies still says nothing; one that moves brings its cursor back.
  await page.waitForTimeout(700);
  for (let i = 0; i < 12; i++) {
    await page.mouse.move(610 + 5 * i, 400);
    await page.waitForTimeout(15);
  }
  await expect.poll(cursor).not.toContain('none');
});

test('short nudges of the mouse bring its cursor back too', async ({ page }) => {
  await newCourse(page);
  await editorReady(page);
  const cdp = await page.context().newCDPSession(page);
  await hover(cdp, 600, 400);
  const cursor = () => page.evaluate(() => getComputedStyle(document.body).cursor);
  await expect.poll(cursor).toBe('none');
  await page.waitForTimeout(700);
  for (let i = 0; i < 6; i++) {
    await page.mouse.move(610 + 6 * i, 400);
    await page.waitForTimeout(320);
  }
  await expect.poll(cursor).not.toBe('none');
});

test('a hand that comes down and a pen that comes near do not flash the cursor', async ({
  page,
}) => {
  await newCourse(page);
  await editorReady(page);
  const cdp = await page.context().newCDPSession(page);
  await hover(cdp, 600, 400);
  const cursor = () => page.evaluate(() => getComputedStyle(document.body).cursor);
  await expect.poll(cursor).toBe('none');
  await page.evaluate(() => {
    const seen = ((window as unknown as { seen: string[] }).seen = []) as string[];
    const look = () => {
      seen.push(getComputedStyle(document.body).cursor);
      requestAnimationFrame(look);
    };
    look();
  });
  await page.waitForTimeout(700);
  // WebKitGTK tells the hand's touch as a mouse where it lies, and the pen that comes near as a
  // mouse as well, a moment before the helper says that it is a pen.
  await page.mouse.move(820, 620);
  await page.waitForTimeout(400);
  for (let i = 0; i < 3; i++) await page.mouse.move(640 - 8 * i, 430 - 8 * i);
  await hover(cdp, 616, 406);
  await page.waitForTimeout(200);
  const seen = await page.evaluate(() => (window as unknown as { seen: string[] }).seen);
  expect(seen.length).toBeGreaterThan(20);
  expect(new Set(seen)).toEqual(new Set(['none']));
});
