// The ink engine around slides, in the app against the MockBackend (review of PR 100, findings
// 3, 5, 8 and 12): the page under the pen when an import ends, no call to the core under the
// pen from a slide that is being drawn, slides in the Seitenübersicht, the export's page choice
// and the lecture tiles, and a second deck that still draws in a worker. Chromium only where
// the pen comes through CDP.

import { deflateSync } from 'node:zlib';
import { expect, test, type Page } from '@playwright/test';
import { calls, count, dash, hold, newCourse, pagesOf, path, probe } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

interface Mock {
  dropPdf(name: string, bytes: Uint8Array): string;
  demoPdf(pages: number, options?: { pad?: number; title?: string }): Uint8Array;
  chooseNext(choice: { name: string; bytes: Uint8Array }): void;
}

const toast = (page: Page) => page.locator('.toast');

async function choosePdf(page: Page): Promise<void> {
  await page.locator('[data-action="insert.sheet"]').click();
}

async function stageOf(page: Page) {
  const box = await page.locator('.stage').boundingBox();
  if (!box) throw new Error('no stage');
  return box;
}

/** The next "Datei wählen" picks a deck of `pages` slides, each with `pad` bytes of filler. */
function nextDeck(page: Page, pages: number, pad = 0, name = 'Folien.pdf'): Promise<void> {
  return page.evaluate(
    ([n, filler, file]) => {
      const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
      mock.chooseNext({ name: file, bytes: mock.demoPdf(n, filler > 0 ? { pad: filler } : {}) });
    },
    [pages, pad, name] as const,
  );
}

/**
 * One slide whose picture has `side` × `side` pixels, drawn before the teal band of the demo
 * slides. Packed twice, 50 MB of picture are a file of a few hundred bytes.
 */
function hugeImagePdf(side: number): Uint8Array {
  const packed = deflateSync(deflateSync(Buffer.alloc((side / 8) * side, 0xff)));
  const content = `q 960 0 0 480 0 0 cm /Im1 Do Q q 0.18 0.44 0.42 rg 0 504 960 36 re f Q`;
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] /Resources << /XObject << /Im1 5 0 R >> >> /Contents 4 0 R >>',
    `<< /Length ${content.length} >>\nstream\n${content}\nendstream`,
    `<< /Type /XObject /Subtype /Image /Width ${side} /Height ${side} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter [/FlateDecode /FlateDecode] /Length ${packed.length} >>\nstream\n${packed.toString('latin1')}\nendstream`,
  ];
  let body = '%PDF-1.7\n';
  const offsets = objects.map((object, i) => {
    const at = body.length;
    body += `${i + 1} 0 obj\n${object}\nendobj\n`;
    return at;
  });
  const xref = body.length;
  body += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const at of offsets) body += `${String(at).padStart(10, '0')} 00000 n \n`;
  body += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(body, 'latin1');
}

/** How many pixels of a part of the screen are dark: ink, on paper or on a slide's light part. */
async function darkPixels(
  page: Page,
  clip: { x: number; y: number; width: number; height: number },
): Promise<number> {
  const png = await page.screenshot({ clip });
  return page.evaluate(
    async ([bytes, w, h]) => {
      const image = await createImageBitmap(
        new Blob([new Uint8Array(bytes)], { type: 'image/png' }),
      );
      const canvas = new OffscreenCanvas(w, h);
      const ctx = canvas.getContext('2d');
      if (!ctx) return -1;
      ctx.drawImage(image, 0, 0, w, h);
      const data = ctx.getImageData(0, 0, w, h).data;
      let dark = 0;
      for (let i = 0; i < data.length; i += 4) {
        if ((data[i] ?? 255) + (data[i + 1] ?? 255) + (data[i + 2] ?? 255) < 240) dark += 1;
      }
      return dark;
    },
    [[...png], clip.width, clip.height] as const,
  );
}

/** The band at the top of a demo slide as the screen shows it (demo-pdf.ts: 0.18 0.44 0.42). */
const BAND = [46, 112, 107];

/** The colour of one screen pixel, from a screenshot of it. */
async function pixelAt(page: Page, x: number, y: number): Promise<number[]> {
  const png = await page.screenshot({ clip: { x, y, width: 1, height: 1 } });
  return page.evaluate(
    async (bytes) => {
      const image = await createImageBitmap(
        new Blob([new Uint8Array(bytes)], { type: 'image/png' }),
      );
      const canvas = new OffscreenCanvas(1, 1);
      const ctx = canvas.getContext('2d');
      ctx?.drawImage(image, 0, 0);
      return [...(ctx?.getImageData(0, 0, 1, 1).data ?? [])].slice(0, 3);
    },
    [...png],
  );
}

/** That teal in a thumbnail, where scaling mixes it with what lies around it. */
const isBand = ([r, g, b]: number[]) =>
  Math.abs((r ?? 0) - 46) < 12 && Math.abs((g ?? 0) - 112) < 12 && Math.abs((b ?? 0) - 107) < 12;

/** The colour two pixels below the top edge, in the middle, of every canvas `selector` finds. */
function topsOf(page: Page, selector: string): Promise<number[][]> {
  return page.evaluate((sel) => {
    return [...document.querySelectorAll<HTMLCanvasElement>(sel)].map((canvas) => {
      if (canvas.width < 8 || canvas.height < 8) return [];
      const at = Math.max(2, Math.round(canvas.height * 0.012));
      const data = canvas
        .getContext('2d')
        ?.getImageData(Math.round(canvas.width / 2), at, 1, 1).data;
      return data ? [data[0] ?? 0, data[1] ?? 0, data[2] ?? 0] : [];
    });
  }, selector);
}

test.describe('the page under the pen', () => {
  test('an import that ends while the person writes on the last page leaves that page where it is', async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== 'chromium', 'the pen comes through CDP');
    await newCourse(page);
    const cdp = await page.context().newCDPSession(page);
    const stage = await stageOf(page);
    await path(cdp, dash(stage.x + 300, stage.y + 200));
    await expect.poll(async () => (await pagesOf(page))[0]?.strokes).toBe(1);
    // Down to the empty page after the last one, where the lecture goes on.
    await page.mouse.move(stage.x + 500, stage.y + 300);
    await page.mouse.wheel(0, 3000);
    await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');
    // The import saves for two seconds; meanwhile the person writes two lines.
    await probe(page, { slow: { 'pdf.import': 2000 } });
    await choosePdf(page);
    await expect.poll(() => count(page, 'pdf.import')).toBe(1);
    await path(cdp, dash(stage.x + 300, stage.y + 500));
    await path(cdp, dash(stage.x + 300, stage.y + 540));
    const lines = { x: stage.x + 290, y: stage.y + 485, width: 120, height: 70 };
    await expect.poll(() => darkPixels(page, lines)).toBeGreaterThan(100);
    const before = await darkPixels(page, lines);

    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
    // Twelve slides came into the lecture. The two lines are where they were written.
    await expect.poll(async () => (await pagesOf(page)).length).toBeGreaterThanOrEqual(13);
    await expect(page.locator('[data-sheet]')).not.toHaveCount(2);
    await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');
    await expect
      .poll(async () => Math.abs((await darkPixels(page, lines)) - before))
      .toBeLessThan(before * 0.2);
    // And the third line lands under them, on the same page.
    await path(cdp, dash(stage.x + 300, stage.y + 580));
    await expect
      .poll(async () => (await pagesOf(page)).map((p) => p.strokes).filter((n) => n > 0))
      .toEqual(expect.arrayContaining([3]));
    const strokes = (await pagesOf(page)).map((p) => p.strokes);
    expect(strokes.reduce((a, b) => a + b, 0)).toBe(4);
    expect(strokes.filter((n) => n > 0).sort()).toEqual([1, 3]);
  });
});

test.describe('slides and the pen', () => {
  test('a slide that is being drawn calls the core no more while the pen is down, and arrives after the lift', async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== 'chromium', 'the pen comes through CDP');
    await newCourse(page);
    const cdp = await page.context().newCDPSession(page);
    // A deck whose every page needs ranges of its own, on a slow disk.
    await nextDeck(page, 12, 700 * 1024, 'Gross.pdf');
    await probe(page, { slow: { 'blob.read': 250 } });
    const stage = await stageOf(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 30_000 });
    // The first slide is on its way: its PDF is being read.
    await expect.poll(() => count(page, 'blob.read')).toBeGreaterThan(0);
    await hold(page, cdp, stage.x + 300, stage.y + 300, 2500);
    const first = await calls(page);
    expect(first.filter((c) => c.down).map((c) => c.op)).toEqual([]);
    // After the lift the reading goes on and the slide arrives: its band at the top.
    const band = { x: stage.x + stage.width / 2, y: stage.y + 10 };
    await expect.poll(() => pixelAt(page, band.x, band.y), { timeout: 30_000 }).toEqual(BAND);
    // Another slide, by scrolling, and the pen at once: the same.
    const seen = first.length;
    await page.mouse.move(stage.x + 500, stage.y + 300);
    await page.mouse.wheel(0, 2500);
    await page.waitForTimeout(260);
    await hold(page, cdp, stage.x + 300, stage.y + 300, 2000);
    const second = (await calls(page)).slice(seen);
    expect(second.filter((c) => c.down).map((c) => c.op)).toEqual([]);
    expect(second.some((c) => c.op === 'blob.read')).toBe(true);
  });

  test('a second deck in the lecture is drawn in a worker like the first', async ({ page }) => {
    const warnings: string[] = [];
    page.on('console', (message) => {
      if (/rendererPorts|Renderer worker disabled/.test(message.text())) {
        warnings.push(message.text());
      }
    });
    await newCourse(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
    await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');
    // Another PDF into the same lecture, then to its first page.
    await nextDeck(page, 4, 2048, 'Zwei.pdf');
    await choosePdf(page);
    await expect(toast(page).last()).toContainText('4 Seiten', { timeout: 15_000 });
    await toast(page).last().getByRole('button', { name: 'Öffnen' }).click();
    const stage = await stageOf(page);
    await expect
      .poll(() => pixelAt(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 15_000 })
      .toEqual(BAND);
    // pdf.js says so when a document finds no renderer worker of its own and draws on the
    // main thread instead.
    expect(warnings).toEqual([]);
  });

  // Security review of 23 December 2026: without a limit such a slide ended the window, and the
  // app opened it again at the next start.
  test('a slide with a picture too large for memory is drawn without the picture', async ({
    page,
  }) => {
    const left: string[] = [];
    page.on('console', (message) => {
      if (/exceeded maximum allowed size/.test(message.text())) left.push(message.text());
    });
    await newCourse(page);
    await page.evaluate(
      (bytes) => {
        const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
        mock.chooseNext({ name: 'Riesig.pdf', bytes: new Uint8Array(bytes) });
      },
      [...hugeImagePdf(20_000)],
    );
    await choosePdf(page);
    await expect(toast(page)).toContainText(/1 Seite zu Vorlesung \d+ hinzugefügt/, {
      timeout: 15_000,
    });
    await toast(page).getByRole('button', { name: 'Öffnen' }).click();
    const stage = await stageOf(page);
    await expect
      .poll(() => pixelAt(page, stage.x + stage.width / 2, stage.y + 10), { timeout: 15_000 })
      .toEqual(BAND);
    expect(left.length).toBeGreaterThan(0);
    // Nothing of the guard against slides that end the window is left behind.
    expect(await page.evaluate(() => Object.keys(localStorage))).not.toContainEqual(
      expect.stringContaining('paigares-drawing:'),
    );
  });
});

test.describe('slides in the previews', () => {
  test('the Seitenübersicht and the export show every slide, not only the ones near the view', async ({
    page,
  }) => {
    await newCourse(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
    await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');
    await toast(page).getByRole('button').last().click();

    await page.keyboard.press('g');
    const overview = page.getByRole('dialog', { name: 'Seitenübersicht' });
    await expect(overview).toBeVisible();
    await expect
      .poll(async () => (await topsOf(page, 'dialog canvas.thumb')).filter(isBand).length, {
        timeout: 20_000,
      })
      .toBe(12);
    await page.keyboard.press('Escape');
    await expect(overview).toHaveCount(0);

    await page.keyboard.press('Control+Shift+E');
    const sheet = page.getByRole('dialog').filter({ hasText: 'PDF exportieren' });
    await expect(sheet).toBeVisible();
    // The page choice paints what is near its view; scroll its last page into it.
    await sheet.locator('canvas').last().scrollIntoViewIfNeeded();
    await expect
      .poll(
        async () => {
          const tops = await page.evaluate(() =>
            [...document.querySelectorAll<HTMLCanvasElement>('dialog canvas, [role=dialog] canvas')]
              .filter((c) => c.width >= 8 && c.height >= 8)
              .map((canvas) => {
                const at = Math.max(2, Math.round(canvas.height * 0.012));
                const data = canvas
                  .getContext('2d')
                  ?.getImageData(Math.round(canvas.width / 2), at, 1, 1).data;
                return data ? [data[0] ?? 0, data[1] ?? 0, data[2] ?? 0] : [];
              }),
          );
          return tops.length > 0 && isBand(tops.at(-1) ?? []);
        },
        { timeout: 20_000 },
      )
      .toBe(true);
  });

  test('the lecture tile shows the slide of its first page', async ({ page }) => {
    await newCourse(page);
    await choosePdf(page);
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 15_000 });
    await page.locator('[data-action="nav.back"]').click();
    await expect(page.locator('[data-action="lecture.continue"]')).toBeVisible();
    await expect(page.locator('[data-thumb="ready"]').first()).toBeVisible({ timeout: 15_000 });
    await expect
      .poll(async () => (await topsOf(page, '[data-thumb="ready"] canvas')).some(isBand), {
        timeout: 15_000,
      })
      .toBe(true);
  });
});
