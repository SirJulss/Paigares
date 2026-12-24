// The page in the hand (the owner's second test on R1, 24 December 2026): scrolled and zoomed at
// once it jumped about, and it stood still the moment the fingers lifted. Fingers come through
// CDP, so this runs in Chromium; the rules have unit tests in packages/ink (page-move.test.ts).
import { expect, test, type CDPSession, type Page } from '@playwright/test';
import { editorReady, newCourse } from './editor-probe';

test.skip(({ browserName }) => browserName !== 'chromium', 'fingers come through CDP');
test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 }, hasTouch: true });

interface Box {
  x: number;
  y: number;
  width: number;
}

/** Where the first page is, in px of the window. */
const sheet = (page: Page): Promise<Box> =>
  page.evaluate(() => {
    const box = document.querySelector('[data-sheet]')?.getBoundingClientRect();
    return { x: box?.x ?? NaN, y: box?.y ?? NaN, width: box?.width ?? NaN };
  });

async function open(page: Page): Promise<CDPSession> {
  await newCourse(page);
  await editorReady(page);
  return page.context().newCDPSession(page);
}

type Points = { x: number; y: number }[];

const touch = (cdp: CDPSession, type: 'touchStart' | 'touchMove' | 'touchEnd', at: Points) =>
  cdp.send('Input.dispatchTouchEvent', { type, touchPoints: at.map((p, id) => ({ ...p, id })) });

/** Two fingers go up by `dy` px and lift while they move. */
async function flick(cdp: CDPSession, dy = -300): Promise<void> {
  const at = (t: number) => [
    { x: 600, y: 560 + dy * t },
    { x: 720, y: 550 + dy * t },
  ];
  await touch(cdp, 'touchStart', at(0));
  for (let i = 1; i <= 25; i++) await touch(cdp, 'touchMove', at(i / 25));
  await touch(cdp, 'touchEnd', []);
}

/** The page's place in every frame from now on, until nothing has moved for ten of them. */
const frames = (page: Page): Promise<Box[]> =>
  page.evaluate(
    () =>
      new Promise((done) => {
        const el = document.querySelector('[data-sheet]') as HTMLElement;
        const out: { x: number; y: number; width: number }[] = [];
        let still = 0;
        const next = () => {
          const { x, y, width } = el.getBoundingClientRect();
          const last = out.at(-1);
          still = last && last.x === x && last.y === y && last.width === width ? still + 1 : 0;
          out.push({ x, y, width });
          if (still < 10 && out.length < 400) requestAnimationFrame(next);
          else done(out);
        };
        requestAnimationFrame(next);
      }),
  );

test('a page that is flicked rolls on and comes to rest', async ({ page }) => {
  const cdp = await open(page);
  await flick(cdp);
  const way = await frames(page);
  const [from, to] = [way[0]?.y ?? 0, way.at(-1)?.y ?? 0];
  expect(to).toBeLessThan(from - 60);
  // It only gets slower, and never comes back.
  for (let i = 1; i < way.length; i++)
    expect(way[i]?.y ?? 0).toBeLessThanOrEqual(way[i - 1]?.y ?? 0);
  expect(way.every((at) => at.x === way[0]?.x)).toBe(true);
});

test('the pen stops a page that rolls, and writes where it touches', async ({ page }) => {
  const cdp = await open(page);
  await flick(cdp);
  const pen = (type: 'mousePressed' | 'mouseMoved' | 'mouseReleased', x: number, y: number) =>
    cdp.send('Input.dispatchMouseEvent', {
      type,
      x,
      y,
      pointerType: 'pen',
      button: 'left',
      buttons: type === 'mouseReleased' ? 0 : 1,
      clickCount: 1,
      force: 0.5,
    });
  await pen('mousePressed', 500, 400);
  const under = await sheet(page);
  for (let i = 1; i <= 12; i++) await pen('mouseMoved', 500 + 10 * i, 400 + (i % 2));
  await page.waitForTimeout(150);
  expect(await sheet(page)).toEqual(under);
  await pen('mouseReleased', 620, 400);
  await page.waitForTimeout(150);
  expect(await sheet(page)).toEqual(under);
});

test('who asked for less motion gets none after the lift', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const cdp = await open(page);
  await flick(cdp);
  const way = await frames(page);
  expect(new Set(way.map((at) => at.y)).size).toBe(1);
});

test('two fingers that zoom hold the page, and it glides back into the middle', async ({
  page,
}) => {
  const cdp = await open(page);
  const start = await sheet(page);
  // Far to the left, where the page is narrower than the window: it was kept in the middle.
  const at = (t: number) => [
    { x: 260, y: 300 },
    { x: 560 - 150 * t, y: 420 - 60 * t },
  ];
  await touch(cdp, 'touchStart', at(0));
  const slip: number[] = [];
  let anchor: number | undefined;
  for (let i = 1; i <= 30; i++) {
    await touch(cdp, 'touchMove', at(i / 30));
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => done(0))));
    const box = await sheet(page);
    if (box.width > start.width * 0.97) continue;
    const middle = at(i / 30).reduce((sum, p) => sum + p.x / 2, 0);
    anchor ??= (middle - box.x) / box.width;
    slip.push(Math.abs(box.x + anchor * box.width - middle));
  }
  expect(slip.length).toBeGreaterThan(10);
  expect(Math.max(...slip)).toBeLessThan(3);
  await touch(cdp, 'touchEnd', []);
  const way = await frames(page);
  const end = way.at(-1) as Box;
  expect(Math.abs(end.x + end.width / 2 - 640)).toBeLessThan(1.5);
  // It was out of the middle, and no frame leaps there.
  expect(Math.abs((way[0]?.x ?? 0) - end.x)).toBeGreaterThan(15);
  expect(new Set(way.map((b) => Math.round(b.x))).size).toBeGreaterThan(4);
});

test('a pinch on the trackpad holds the page too; under the wheel of a mouse it stays in the middle', async ({
  page,
}) => {
  await open(page);
  const start = await sheet(page);
  const zoom = (deltaY: number) =>
    page.evaluate(
      (by) =>
        document.elementFromPoint(300, 400)?.dispatchEvent(
          new WheelEvent('wheel', {
            deltaY: by,
            ctrlKey: true,
            clientX: 300,
            clientY: 400,
            bubbles: true,
            cancelable: true,
          }),
        ),
      deltaY,
    );
  const middle = (box: Box) => box.x + box.width / 2;
  for (let i = 0; i < 12; i++) await zoom(8);
  const held = await sheet(page);
  expect(held.width).toBeLessThan(start.width * 0.9);
  const under = (box: Box) => (300 - box.x) / box.width;
  expect(Math.abs(under(held) - under(start))).toBeLessThan(0.01);
  const back = await page.waitForTimeout(250).then(() => frames(page));
  expect(Math.abs(middle(back.at(-1) as Box) - 640)).toBeLessThan(1.5);
  await zoom(100);
  await expect.poll(async () => (await sheet(page)).width).toBeLessThan(held.width * 0.9);
  expect(Math.abs(middle(await sheet(page)) - 640)).toBeLessThan(1.5);
});
