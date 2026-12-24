// Slides with the pictures and fonts pdf.js needs files of its own for (issue 88): JPEG 2000 and
// JBIG2 (Acrobat's small PDFs), CCITT fax (scans), Symbol and ZapfDingbats. Before, they were
// missing on a slide without a word. The app runs under the CSP of the desktop app here: pdf.js
// may not fetch the files, so the page hands them over from scripts of its own (ADR-0050).

import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { picturePdf } from '../picture-pdf';
import { newCourse } from './editor-probe';

test.use({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });

interface Mock {
  call(op: string, args: object): Promise<unknown>;
  chooseNext(choice: { name: string; bytes: Uint8Array }): void;
}

const CONFIG = new URL('../../crates/app/tauri.conf.json', import.meta.url);
const CSP = (JSON.parse(readFileSync(CONFIG, 'utf8')) as { app: { security: { csp: string } } }).app
  .security.csp;

/** What the page loaded, by path, and what the CSP refused. */
interface Seen {
  requests: string[];
  refused: string[];
}

/** From now on every answer of the server carries the CSP of the desktop app. */
async function underCsp(page: Page, origin: string): Promise<Seen> {
  const seen: Seen = { requests: [], refused: [] };
  page.on('request', (request) => {
    const url = request.url();
    if (/^(data|blob):/.test(url)) return;
    seen.requests.push(url.startsWith(`${origin}/`) ? url.slice(origin.length) : url);
  });
  page.on('console', (message) => {
    if (/content security policy/i.test(message.text())) seen.refused.push(message.text());
  });
  await page.route('**/*', async (route) => {
    const response = await route.fetch();
    const headers = { ...response.headers(), 'content-security-policy': CSP };
    await route.fulfill({ response, headers });
  });
  return seen;
}

/** The decoders and fonts among the requests, by the start of their names. */
const dataOf = (seen: Seen) =>
  seen.requests
    .map((url) => /\/(openjpeg|jbig2|Foxit[A-Za-z]+)\.[^/]*$/.exec(url)?.[1])
    .filter((name) => name !== undefined)
    .sort();

const toast = (page: Page) => page.locator('.toast');

/** Imports a PDF into the open lecture, whose empty first page it replaces. */
async function importPdf(page: Page, bytes: Uint8Array, pages: number): Promise<void> {
  await page.evaluate(
    (pdf) => {
      const mock = (globalThis as unknown as { paigaresMock: Mock }).paigaresMock;
      mock.chooseNext({ name: 'Folien.pdf', bytes: new Uint8Array(pdf) });
    },
    [...bytes],
  );
  await page.locator('[data-action="insert.sheet"]').click();
  await expect(toast(page)).toContainText(pages === 1 ? '1 Seite' : `${pages} Seiten`, {
    timeout: 20_000,
  });
  await toast(page).getByRole('button', { name: 'Öffnen' }).click();
}

/** A point of a slide in PDF points from its top left, and the colour it shows there. */
type Point = [x: number, y: number, rgb: number[]];

const BAND: Point = [480, 18, [46, 112, 107]];
const WHITE = [255, 255, 255];
const BLACK = [0, 0, 0];
const RED = [200, 30, 40];
const GREEN = [30, 140, 60];
const BLUE = [20, 70, 190];
const YELLOW = [240, 200, 40];

/** Where the slides of picture-pdf.ts show what. */
const POINTS = {
  jpx: [
    BAND,
    [140, 180, RED],
    [340, 180, GREEN],
    [140, 380, BLUE],
    [340, 380, YELLOW],
    [600, 300, WHITE],
  ],
  bilevel: [
    BAND,
    [90, 300, BLACK],
    [190, 300, WHITE],
    // The same picture as a mask, filled with red.
    [330, 300, [255, 0, 0]],
    [430, 300, WHITE],
    [570, 300, BLACK],
    [670, 300, WHITE],
  ],
  broken: [
    BAND,
    [90, 180, WHITE],
    [330, 180, WHITE],
    [570, 180, WHITE],
    [90, 370, RED],
    [190, 370, GREEN],
    [90, 470, BLUE],
    [190, 470, YELLOW],
    [330, 420, BLACK],
    [430, 420, WHITE],
  ],
} satisfies Record<string, Point[]>;

/**
 * The slide at the top of the stage as the screen shows it, scaled to its 960 × 540 points: the
 * colours at `points`, and for each of `areas` (from x to x, below the band) the box around what is
 * dark there.
 */
async function look(
  page: Page,
  points: Point[],
  areas: [from: number, to: number][] = [],
): Promise<{ colours: number[][]; boxes: number[][] }> {
  const stage = await page.locator('.stage').boundingBox();
  const sheets = await page.locator('[data-sheet]').all();
  const boxes = await Promise.all(sheets.map((sheet) => sheet.boundingBox()));
  const top = (stage?.y ?? 0) + 10;
  const box = boxes.find((b) => b && b.y <= top && top < b.y + b.height);
  if (!box) throw new Error('no page at the top of the stage');
  const clip = { x: box.x, y: box.y, width: box.width, height: (box.width * 540) / 960 };
  const png = await page.screenshot({ clip });
  return page.evaluate(
    async ([bytes, at, parts]) => {
      const image = await createImageBitmap(
        new Blob([new Uint8Array(bytes)], { type: 'image/png' }),
      );
      const canvas = new OffscreenCanvas(960, 540);
      const ctx = canvas.getContext('2d');
      if (!ctx) throw new Error('no canvas');
      ctx.drawImage(image, 0, 0, 960, 540);
      const colours = at.map(([x, y]) => [...ctx.getImageData(x, y, 1, 1).data].slice(0, 3));
      const boxes = parts.map(([from, to]) => {
        const { data, width, height } = ctx.getImageData(from, 45, to - from, 420);
        const xs: number[] = [];
        const ys: number[] = [];
        for (let i = 0; i < width * height; i++) {
          if ((data[i * 4] ?? 255) > 128) continue;
          xs.push(from + (i % width));
          ys.push(45 + Math.floor(i / width));
        }
        const least = (of: number[]) => of.reduce((m, v) => Math.min(m, v), Infinity);
        const most = (of: number[]) => of.reduce((m, v) => Math.max(m, v), -Infinity);
        return [least(xs), least(ys), most(xs), most(ys)];
      });
      return { colours, boxes };
    },
    [[...png], points.map(([x, y]) => [x, y] as const), areas] as const,
  );
}

/** The points whose colour is not what it should be, in words; empty when all is right. */
function wrong(points: Point[], colours: number[][]): string[] {
  return points.flatMap(([x, y, rgb], i) => {
    const seen = colours[i] ?? [];
    const near = rgb.every((value, c) => Math.abs(value - (seen[c] ?? -99)) <= 12);
    return near ? [] : [`(${x}, ${y}) is ${seen.join(' ')}, not ${rgb.join(' ')}`];
  });
}

async function expectOnScreen(page: Page, points: Point[]): Promise<void> {
  await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');
  await expect
    .poll(async () => wrong(points, (await look(page, points)).colours), { timeout: 15_000 })
    .toEqual([]);
}

test.describe('in the editor, under the CSP of the app', () => {
  test('JPEG 2000 pictures show', async ({ page, baseURL }) => {
    const seen = await underCsp(page, baseURL ?? '');
    await newCourse(page);
    await importPdf(page, picturePdf('jpx'), 1);
    await expectOnScreen(page, POINTS.jpx);
    // The decoder came when this slide asked for it, and nothing it did not ask for.
    expect(dataOf(seen)).toEqual(['openjpeg']);
    expect(seen.refused).toEqual([]);
    expect(seen.requests.filter((url) => !url.startsWith('/'))).toEqual([]);
    // The CSP is in force: a file of the app's own address may not be fetched.
    const fetched = await page.evaluate(() =>
      fetch('./favicon.png').then(
        () => true,
        () => false,
      ),
    );
    expect(fetched).toBe(false);
  });

  test('JBIG2 and fax pictures show, also as a mask', async ({ page, baseURL }) => {
    const seen = await underCsp(page, baseURL ?? '');
    await newCourse(page);
    await importPdf(page, picturePdf('bilevel'), 1);
    await expectOnScreen(page, POINTS.bilevel);
    expect(dataOf(seen)).toEqual(['jbig2']);
    expect(seen.refused).toEqual([]);
  });

  test('Symbol and ZapfDingbats show their own signs, not those of another font', async ({
    page,
    baseURL,
  }) => {
    const seen = await underCsp(page, baseURL ?? '');
    await newCourse(page);
    await importPdf(page, picturePdf('symbols'), 1);
    await expectOnScreen(page, [BAND]);
    // The size of the two signs in the fonts; those of a system are smaller, or an empty box.
    const real = [
      [53, 163, 331, 440],
      [505, 89, 778, 434],
    ];
    const areas: [number, number][] = [
      [5, 470],
      [480, 955],
    ];
    await expect
      .poll(async () => {
        const { boxes } = await look(page, [], areas);
        const off = boxes.flatMap((box, i) =>
          box.map((value, side) => Math.abs(value - (real[i]?.[side] ?? 0))),
        );
        return Math.max(...off);
      })
      .toBeLessThan(5);
    expect(dataOf(seen)).toEqual(['FoxitDingbats', 'FoxitSymbol']);
    expect(seen.refused).toEqual([]);
  });

  test('a slide without such pictures loads no decoder and no font', async ({ page, baseURL }) => {
    const seen = await underCsp(page, baseURL ?? '');
    await newCourse(page);
    await page.locator('[data-action="insert.sheet"]').click();
    await expect(toast(page)).toContainText('12 Seiten', { timeout: 20_000 });
    await expectOnScreen(page, [BAND]);
    expect(dataOf(seen)).toEqual([]);
  });

  test('a picture that is broken or wants too much memory costs only itself', async ({ page }) => {
    await newCourse(page);
    await importPdf(page, picturePdf('broken', 'jpx'), 2);
    await expectOnScreen(page, POINTS.broken);
  });
});

test('the Seitenübersicht and the exported slides show the pictures too', async ({ page }) => {
  await newCourse(page);
  await importPdf(page, picturePdf('jpx', 'bilevel'), 2);
  await expect(page.locator('[data-tiles]')).toHaveAttribute('data-tiles', 'ready');

  await page.keyboard.press('g');
  const overview = page.getByRole('dialog', { name: 'Seitenübersicht' });
  await expect(overview).toBeVisible();
  const slides = [POINTS.jpx, POINTS.bilevel];
  await expect
    .poll(
      async () => {
        const seen = await page.evaluate(
          (all) =>
            [...document.querySelectorAll<HTMLCanvasElement>('dialog canvas.thumb')]
              .slice(0, all.length)
              .map((canvas, i) =>
                (all[i] ?? []).map(([x, y]) => {
                  const k = canvas.width / 960;
                  const data = canvas.getContext('2d')?.getImageData(x * k, y * k, 1, 1).data;
                  return [...(data ?? [])].slice(0, 3);
                }),
              ),
          slides.map((points) => points.map(([x, y]) => [x, y] as const)),
        );
        return slides.map((points, i) => wrong(points, seen[i] ?? []));
      },
      { timeout: 20_000 },
    )
    .toEqual([[], []]);
  await page.keyboard.press('Escape');
  await expect(overview).toHaveCount(0);

  // What the window hands to the core for an export (`renderPagePicture`), read back as pictures.
  await page.evaluate(() => {
    const w = globalThis as unknown as { paigaresMock: Mock; sentSlides: Uint8Array[] };
    const call = w.paigaresMock.call.bind(w.paigaresMock);
    w.sentSlides = [];
    w.paigaresMock.call = (op, args) => {
      if (op === 'export.slide') w.sentSlides.push((args as { payload: Uint8Array }).payload);
      return call(op, args);
    };
  });
  const file = page.waitForEvent('download', { timeout: 30_000 });
  await page.keyboard.press('Control+Shift+E');
  const sheet = page.getByRole('dialog', { name: /exportieren/ });
  await sheet.getByRole('radio', { name: /Handschrift-PDF/ }).check();
  await sheet.locator('[data-action="export.run"]').click();
  await file;
  const sent = await page.evaluate(
    (all) =>
      Promise.all(
        (globalThis as unknown as { sentSlides: Uint8Array<ArrayBuffer>[] }).sentSlides.map(
          async (payload, i) => {
            const image = await createImageBitmap(new Blob([payload]));
            const canvas = new OffscreenCanvas(960, 540);
            const ctx = canvas.getContext('2d');
            ctx?.drawImage(image, 0, 0, 960, 540);
            return (all[i] ?? []).map(([x, y]) =>
              [...(ctx?.getImageData(x, y, 1, 1).data ?? [])].slice(0, 3),
            );
          },
        ),
      ),
    slides.map((points) => points.map(([x, y]) => [x, y] as const)),
  );
  expect(sent).toHaveLength(2);
  expect(slides.map((points, i) => wrong(points, sent[i] ?? []))).toEqual([[], []]);
});
