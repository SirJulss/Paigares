// The page stays where it is pushed (the owner's first test of 24 December 2026: "it tries hard
// to keep the page in the middle, although I swipe to the left to write further on the right").
// Fingers come through CDP, so this runs in Chromium; the rules have unit tests in packages/ink.
import { expect, test, type CDPSession, type Page } from '@playwright/test';
import { editorReady, newCourse } from './editor-probe';

test.skip(({ browserName }) => browserName !== 'chromium', 'fingers come through CDP');
test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 }, hasTouch: true });

/** The top left corner of the first page, in px of the window. */
const corner = (page: Page) =>
  page.evaluate(() => {
    const box = document.querySelector('[data-sheet]')?.getBoundingClientRect();
    return { x: Math.round(box?.x ?? NaN), y: Math.round(box?.y ?? NaN) };
  });

async function drag(cdp: CDPSession, dx: number, dy: number, fingers = 1, steps = 20) {
  const at = (t: number) =>
    Array.from({ length: fingers }, (_, id) => ({
      x: 640 + id * 120 + dx * t,
      y: 420 + dy * t,
      id,
    }));
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(0) });
  for (let i = 1; i <= steps; i++) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(i / steps) });
  }
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}

/** Where the page comes to rest: it rolls on for a moment after the fingers lift. */
async function rest(page: Page) {
  let at = await corner(page);
  await expect
    .poll(async () => {
      const was = at;
      await page.waitForTimeout(100);
      at = await corner(page);
      return at.x === was.x && at.y === was.y;
    })
    .toBe(true);
  return at;
}

test('the page stays where two fingers push it, and scrolls straight on', async ({ page }) => {
  await newCourse(page);
  await editorReady(page);
  const cdp = await page.context().newCDPSession(page);
  const start = await corner(page);
  await drag(cdp, -300, 10, 2);
  await expect.poll(async () => (await corner(page)).x).toBeLessThan(start.x - 270);
  const put = await rest(page);
  // A scroll that slants, as a hand does, moves it up and not to the side.
  await drag(cdp, 50, -260, 2);
  await expect.poll(async () => (await corner(page)).y).toBeLessThan(put.y - 200);
  expect((await rest(page)).x).toBe(put.x);
  // Fitting the width brings it back to the middle.
  await page.keyboard.press('ControlOrMeta+0');
  await expect.poll(async () => (await corner(page)).x).toBe(start.x);
});

test('the trackpad pushes the page too, and a slanted scroll does not', async ({ page }) => {
  await newCourse(page);
  await editorReady(page);
  const start = await corner(page);
  await page.mouse.move(640, 420);
  for (let i = 0; i < 12; i++) await page.mouse.wheel(3, 30);
  await expect.poll(async () => (await corner(page)).y).toBeLessThan(start.y - 100);
  expect((await corner(page)).x).toBe(start.x);
  await page.waitForTimeout(300);
  for (let i = 0; i < 12; i++) await page.mouse.wheel(20, 1);
  // All of it but the few px in which the direction shows.
  await expect.poll(async () => (await corner(page)).x).toBeLessThanOrEqual(start.x - 220);
});
