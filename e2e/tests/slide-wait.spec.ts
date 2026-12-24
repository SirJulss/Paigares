// A page whose slide waits for its PDF (ADR-0051), in the app against the MockBackend: the
// device has the pages from its home server, the file is not here yet. The page says so in
// place of blank paper, in words that fit what is known, the pen still writes on it, and the
// slide shows by itself once the file is here.

import { expect, test, type Locator, type Page } from '@playwright/test';
import { count, dash, newCourse, path, probe } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

interface Mock {
  blobsAway(key?: string): void;
}

const SHOTS = process.env['SLIDE_WAIT_SHOTS'];
/** The band at the top of a demo slide as the screen shows it (demo-pdf.ts). */
const BAND = [46, 112, 107];

function away(page: Page, key?: string): Promise<void> {
  return page.evaluate((k) => {
    (globalThis as unknown as { paigaresMock: Mock }).paigaresMock.blobsAway(k);
  }, key);
}

interface Clip {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** What the screen shows in `clip`: red, green and blue of its darkest pixel. */
async function darkest(page: Page, clip: Clip): Promise<number[]> {
  const png = await page.screenshot({ clip });
  return page.evaluate(
    async (bytes) => {
      const image = await createImageBitmap(
        new Blob([new Uint8Array(bytes)], { type: 'image/png' }),
      );
      const canvas = new OffscreenCanvas(image.width, image.height);
      const ctx = canvas.getContext('2d');
      if (!ctx) return [];
      ctx.drawImage(image, 0, 0);
      const { data } = ctx.getImageData(0, 0, image.width, image.height);
      let found: number[] = [];
      let least = Infinity;
      for (let i = 0; i < data.length; i += 4) {
        const rgb = [...data.slice(i, i + 3)];
        const sum = rgb.reduce((a, b) => a + b, 0);
        if (sum < least) [least, found] = [sum, rgb];
      }
      return found;
    },
    [...png],
  );
}

const pixel = (page: Page, x: number, y: number) => darkest(page, { x, y, width: 1, height: 1 });
const sum = (rgb: number[]) => rgb.reduce((a, b) => a + b, 0);

async function boxOf(locator: Locator): Promise<Clip> {
  const box = await locator.boundingBox();
  if (!box) throw new Error('not on screen');
  return box;
}

for (const scheme of ['light', 'dark'] as const) {
  test(`a slide that waits for its file says so and arrives by itself (${scheme})`, async ({
    page,
    browserName,
  }) => {
    const errors: string[] = [];
    page.on('console', (message) => {
      if (message.type() === 'error') errors.push(message.text());
    });
    await page.emulateMedia({ colorScheme: scheme });
    await newCourse(page);
    // The file is on its way from the home server when the slides come in.
    await away(page, 'error.blob_on_its_way');
    await page.locator('[data-action="insert.sheet"]').click();
    await expect(page.locator('.toast')).toContainText('12 Seiten', { timeout: 15_000 });
    const note = page.locator('.slide-note');
    await expect(note).toHaveText('Die Folie wird vom Heimserver geladen.', { timeout: 10_000 });
    // A hairline marks where the slide will lie: it is on the screen, and nothing fills it.
    const edge = page.locator('.slide-edge');
    await expect(edge).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    // The page may still be on its way to the slide: the place is looked up again each time.
    await expect(async () => {
      const place = await boxOf(edge);
      const corner = { x: place.x, y: place.y + 40, width: 1, height: 1 };
      const inside = { ...corner, x: place.x + 3 };
      expect(sum(await darkest(page, corner))).toBeLessThan(sum(await darkest(page, inside)) - 60);
      // No rules under it: its place is not a page to write on. The hairline alone is there.
      const across = { x: place.x + 3, y: place.y + 40, width: 400, height: 120 };
      expect(await darkest(page, across)).toEqual([255, 253, 248]);
    }).toPass({ timeout: 10_000 });
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/slide-wait-fetching-${scheme}.png` });

    // The pen writes on the page all the same (the pen comes through CDP: Chromium).
    if (browserName === 'chromium') {
      const stage = await page.locator('.stage').boundingBox();
      if (!stage) throw new Error('no stage');
      const cdp = await page.context().newCDPSession(page);
      await probe(page);
      await path(cdp, dash(stage.x + 300, stage.y + 420));
      await expect.poll(() => count(page, 'ink.add')).toBe(1);
    }

    // The home server does not have the file either: nothing is promised.
    await away(page, 'error.blob_not_on_server');
    await expect(note).toContainText('Der Heimserver hat die PDF dieser Folie nicht.', {
      timeout: 40_000,
    });
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/slide-wait-not-on-server-${scheme}.png` });

    // The file arrives: the slide shows without leaving the lecture, and the note goes.
    await away(page);
    await expect(note).toHaveCount(0, { timeout: 10_000 });
    await expect(edge).toHaveCount(0);
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await expect
      .poll(() => pixel(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 10_000 })
      .toEqual(BAND);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/slide-arrived-${scheme}.png` });
    expect(errors).toEqual([]);
  });
}

// Round of 24 December 2026: the note had a ground of its own, and ink written under it was out
// of sight for as long as the file was missing.
test('what is written over the note stays in sight', async ({ page }) => {
  await newCourse(page);
  await away(page, 'error.blob_not_on_server');
  await page.locator('[data-action="insert.sheet"]').click();
  const note = page.locator('.slide-note');
  await expect(note).toBeVisible({ timeout: 15_000 });
  // Between the two lines of the note, where nothing else is dark.
  const box = await boxOf(note);
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const gap = { x: x - 40, y: y - 1, width: 80, height: 2 };
  expect(sum(await darkest(page, gap))).toBeGreaterThan(450);
  await page.mouse.move(box.x - 40, y);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width + 40, y, { steps: 12 });
  await page.mouse.up();
  await expect.poll(async () => sum(await darkest(page, gap))).toBeLessThan(150);
  await expect(note).toBeVisible();
});

// The same round: on phones the page lay over the note, and with two slides in view only the
// first one said why it is blank.
test.describe('on a phone', () => {
  test.use({ viewport: { width: 412, height: 915 }, hasTouch: true });

  test('every slide in view that waits says so, over the page', async ({ page }) => {
    await newCourse(page);
    await away(page, 'error.blob_not_on_server');
    await page.locator('[data-action="more.open"]').click();
    await page.locator('[role="menu"] [data-action="insert.pdf"]').click();
    await expect(page.locator('.toast')).toContainText('12 Seiten', { timeout: 15_000 });
    await page.locator('.toast .close').click();
    const notes = page.locator('.slide-note');
    await expect(notes).toHaveCount(2, { timeout: 10_000 });
    for (const note of await notes.all()) {
      await expect(note).toHaveText(/^Der Heimserver hat die PDF dieser Folie nicht\./);
      // Its letters are on the screen, not only in the page's source.
      expect(sum(await darkest(page, await boxOf(note)))).toBeLessThan(450);
    }
    // A screen reader hears it once.
    await expect(
      page.getByRole('status').filter({ hasText: 'Der Heimserver hat die PDF' }),
    ).toHaveCount(1);
  });
});
