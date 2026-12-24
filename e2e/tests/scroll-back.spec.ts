// The owner's third test on R1 (24 December 2026): "when I only scroll without zooming and go
// back up, nothing renders any more". WebKitGTK shows a canvas empty that it had shown before,
// once it leaves the rendering and comes back, so only a picture of the screen can tell: the
// pixels are all there.
import { expect, test, type Page } from '@playwright/test';
import { editorReady, stillShot } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

/** The part of the page in the middle of the window, without the bar and the page indicator. */
const CLIP = { x: 100, y: 160, width: 900, height: 560 };

const settled = (page: Page) =>
  expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');

test('the page is all there after scrolling down and back up', async ({ page }) => {
  await page.goto('/?mock=demo');
  await page.evaluate(async () => {
    const mock = (globalThis as unknown as { paigaresMock: { call: Call } }).paigaresMock;
    type Call = (name: string, args: object) => Promise<Record<string, { id: string }[]>>;
    const course = (await mock.call('library.list', {}))['courses']?.[0]?.id;
    const { sections } = await mock.call('course.get', { course });
    location.hash = `#/course/${course}/lecture/${sections?.[0]?.id}`;
  });
  await editorReady(page);
  await settled(page);
  await page.mouse.move(600, 400);
  await page.keyboard.press('Home');
  const before = await stillShot(page, CLIP);
  // One screen in steps: the tiles at the top leave the screen, stay near it, and come back.
  for (const dy of [120, 120, 120, 120, 120, 120, -120, -120, -120, -120, -120, -120]) {
    await page.mouse.wheel(0, dy);
    await page.waitForTimeout(60);
  }
  await settled(page);
  const after = await stillShot(page, CLIP);
  expect(after.equals(before)).toBe(true);
});
