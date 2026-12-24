// A page whose slide waits for its PDF (ADR-0052), in the app against the MockBackend: the
// device has the pages from its home server, the file is not here yet. The page says so in
// place of blank paper, in words that fit what is known, the pen still writes on it, and the
// slide shows by itself once the file is here.

import { expect, test, type Page } from '@playwright/test';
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

async function pixel(page: Page, x: number, y: number): Promise<number[]> {
  const png = await page.screenshot({ clip: { x, y, width: 1, height: 1 } });
  return page.evaluate(
    async (bytes) => {
      const image = await createImageBitmap(
        new Blob([new Uint8Array(bytes)], { type: 'image/png' }),
      );
      const canvas = new OffscreenCanvas(1, 1);
      const ctx = canvas.getContext('2d');
      if (!ctx) return [];
      ctx.drawImage(image, 0, 0);
      return [...ctx.getImageData(0, 0, 1, 1).data.slice(0, 3)];
    },
    [...png],
  );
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
    await expect(note).toContainText('Der Heimserver hat die PDF dieser Folie noch nicht.', {
      timeout: 40_000,
    });
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/slide-wait-not-on-server-${scheme}.png` });

    // The file arrives: the slide shows without leaving the lecture, and the note goes.
    await away(page);
    await expect(note).toHaveCount(0, { timeout: 10_000 });
    const stage = await page.locator('.stage').boundingBox();
    if (!stage) throw new Error('no stage');
    await expect
      .poll(() => pixel(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 10_000 })
      .toEqual(BAND);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/slide-arrived-${scheme}.png` });
    expect(errors).toEqual([]);
  });
}
