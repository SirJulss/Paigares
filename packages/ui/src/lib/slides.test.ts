// The editor's slides between the engine and the core (review of PR 100, findings 8 and 10):
// no call to the core while the pen is down, and which failures are for good.

import type { Backend } from '@paigares/api';
import type * as Ink from '@paigares/ink';
import { PdfOpenError } from '@paigares/ink';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { drawGuard } from './draw-guard';
import { exportSlides, slidePictures } from './slides';

const pdf = vi.hoisted(() => ({
  /** What the next `PdfDocument.open` fails with. */
  openFails: [] as unknown[],
  /** What the next `render` calls fail with. */
  renderFails: [] as unknown[],
  opened: 0,
  closed: 0,
  /** Opened and not closed yet, and the most of them at once. */
  open: 0,
  openMost: 0,
  /** What `renderPagePicture` was asked: page, dpi, bytes. */
  pictures: [] as { page: number; dpi: number; bytes: number | undefined }[],
  prepared: 0,
}));

vi.mock('@paigares/ink', async (original) => {
  const real = await original<typeof Ink>();
  const PdfDocument = {
    prepare() {
      pdf.prepared += 1;
      return Promise.resolve();
    },
    async open(source: { read(offset: number, len: number): Promise<Uint8Array> }) {
      // pdf.js reads the file while it opens it.
      await source.read(0, 16);
      const failure = pdf.openFails.shift();
      if (failure !== undefined) throw failure;
      pdf.opened += 1;
      pdf.open += 1;
      pdf.openMost = Math.max(pdf.openMost, pdf.open);
      return {
        // A 4:3 slide.
        pageSize: () => Promise.resolve({ w: 720, h: 540 }),
        async renderPagePicture(page: number, dpi: number, bytes?: number, signal?: AbortSignal) {
          await source.read(1024, 16);
          signal?.throwIfAborted();
          pdf.pictures.push({ page, dpi, bytes });
          const failure = pdf.renderFails.shift();
          if (failure !== undefined) throw failure;
          return new Uint8Array([page]);
        },
        async render(page: number, width: number) {
          await source.read(1024, 16);
          const failure = pdf.renderFails.shift();
          if (failure !== undefined) throw failure;
          return { page, width } as unknown as ImageBitmap;
        },
        close() {
          pdf.closed += 1;
          pdf.open -= 1;
          return Promise.resolve();
        },
      };
    },
  };
  return { ...real, PdfDocument };
});

/** A core that only reads blobs, and may be told to fail. */
function fakeCore() {
  const state = { reads: 0, fail: 0 };
  const core = {
    call: (op: string) => {
      if (op !== 'blob.read') return Promise.reject(new Error(`unexpected ${op}`));
      state.reads += 1;
      if (state.fail > 0) {
        state.fail -= 1;
        return Promise.reject(new Error('the core is busy'));
      }
      return Promise.resolve(new Uint8Array(16));
    },
  } as unknown as Backend;
  return { core, state };
}

/** A pen gate as the app's. */
function gate() {
  let down = false;
  let waiting: (() => void)[] = [];
  return {
    set(next: boolean) {
      down = next;
      if (down) return;
      const go = waiting;
      waiting = [];
      for (const resolve of go) resolve();
    },
    up: () => (down ? new Promise<void>((resolve) => waiting.push(resolve)) : Promise.resolve()),
  };
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));
const signal = () => new AbortController().signal;
const permanent = (error: unknown) => (error as { permanent?: unknown }).permanent === true;

beforeEach(() => {
  pdf.openFails = [];
  pdf.renderFails = [];
  pdf.opened = 0;
  pdf.closed = 0;
  pdf.open = 0;
  pdf.openMost = 0;
  pdf.pictures = [];
  pdf.prepared = 0;
});

describe('the slides of a screen', () => {
  it('can be made before the app has its core', () => {
    // The Kurs screen's previews make theirs when their module loads.
    expect(() => slidePictures()).not.toThrow();
  });
});

describe('the slides and the pen', () => {
  it('reads nothing from the core while the pen is down, and goes on at the lift', async () => {
    const { core, state } = fakeCore();
    const pen = gate();
    const slides = slidePictures(pen.up, core);
    // The pen is down when the engine's picture begins to load (it began just before).
    pen.set(true);
    const picture = slides.source('blob#2', 800, signal());
    await tick();
    expect(state.reads).toBe(0);
    pen.set(false);
    await tick();
    // Open, and in the middle of it the pen again.
    expect(state.reads).toBeGreaterThan(0);
    await expect(picture).resolves.toEqual({ page: 2, width: 800 });
    const before = state.reads;
    pen.set(true);
    const next = slides.source('blob#3', 800, signal());
    await tick();
    expect(state.reads).toBe(before);
    pen.set(false);
    await expect(next).resolves.toEqual({ page: 3, width: 800 });
    expect(state.reads).toBeGreaterThan(before);
  });
});

describe('a slide that fails', () => {
  it('takes a busy core as passing and opens the PDF afresh the next time', async () => {
    const { core, state } = fakeCore();
    const slides = slidePictures(() => Promise.resolve(), core);
    state.fail = 1;
    const first = await slides.source('blob#1', 800, signal()).catch((e: unknown) => e);
    expect(first).toBeInstanceOf(Error);
    expect(permanent(first)).toBe(false);
    await expect(slides.source('blob#1', 800, signal())).resolves.toBeDefined();
    expect(pdf.opened).toBe(1);
  });

  it('takes a file pdf.js cannot read as gone for good', async () => {
    const { core } = fakeCore();
    const slides = slidePictures(() => Promise.resolve(), core);
    pdf.openFails.push(new PdfOpenError('unreadable'));
    const error = await slides.source('blob#1', 800, signal()).catch((e: unknown) => e);
    expect(permanent(error)).toBe(true);
  });

  it('takes a read that fails while a page is drawn as passing, and drops that document', async () => {
    const { core } = fakeCore();
    const slides = slidePictures(() => Promise.resolve(), core);
    pdf.renderFails.push(new PdfOpenError('unreadable', new Error('busy'), 'read'));
    const error = await slides.source('blob#1', 800, signal()).catch((e: unknown) => e);
    expect(permanent(error)).toBe(false);
    await tick();
    // The document that saw the failed read fails every later call: it is closed, and the
    // next picture opens the PDF again.
    expect(pdf.closed).toBe(1);
    await expect(slides.source('blob#1', 800, signal())).resolves.toBeDefined();
    expect(pdf.opened).toBe(2);
  });

  it('gives a page pdf.js fails to draw three tries, then takes it as gone', async () => {
    const { core } = fakeCore();
    const slides = slidePictures(() => Promise.resolve(), core);
    const ask = () => slides.source('blob#4', 800, signal()).catch((e: unknown) => e);
    pdf.renderFails.push(new Error('draw'), new Error('draw'), new Error('draw'));
    expect(permanent(await ask())).toBe(false);
    expect(permanent(await ask())).toBe(false);
    expect(permanent(await ask())).toBe(true);
    // Another page of the same PDF is not judged by it.
    await expect(slides.source('blob#5', 800, signal())).resolves.toBeDefined();
    // A page that came through once starts over.
    pdf.renderFails.push(new Error('draw'));
    expect(permanent(await slides.source('blob#5', 800, signal()).catch((e: unknown) => e))).toBe(
      false,
    );
  });

  it('is left out when drawing it ended the window twice', async () => {
    const { core } = fakeCore();
    const slides = slidePictures(() => Promise.resolve(), core);
    const began = vi.spyOn(drawGuard, 'begin').mockReturnValueOnce(false);
    const ended = vi.spyOn(drawGuard, 'end');
    const error = await slides.source('blob#7', 800, signal()).catch((e: unknown) => e);
    expect(permanent(error)).toBe(true);
    // A slide that fails to draw came to an end all the same, and so did one that was drawn.
    pdf.renderFails.push(new Error('draw'));
    await slides.source('blob#8', 800, signal()).catch(() => {});
    await slides.source('blob#8', 800, signal());
    expect(began.mock.calls.flat()).toEqual(['blob#7', 'blob#8', 'blob#8']);
    expect(ended.mock.calls.flat()).toEqual(['blob#8', 'blob#8']);
    vi.restoreAllMocks();
  });

  it('does not judge a picture that was aborted', async () => {
    const { core } = fakeCore();
    const slides = slidePictures(() => Promise.resolve(), core);
    for (let i = 0; i < 5; i++) {
      const abort = new AbortController();
      pdf.renderFails.push(new DOMException('aborted', 'AbortError'));
      const asked = slides.source('blob#6', 800, abort.signal).catch((e: unknown) => e);
      abort.abort();
      expect(permanent(await asked)).toBe(false);
    }
    await expect(slides.source('blob#6', 800, signal())).resolves.toBeDefined();
  });
});

describe('the slides of an export', () => {
  const up = () => Promise.resolve();
  /** What a picture may take. */
  const ROOM = 4_000_000;

  it('are drawn at the width asked for, from one open PDF at a time', async () => {
    const { core } = fakeCore();
    const slides = exportSlides(up, core);
    await slides.ready();
    expect(pdf.prepared).toBe(1);
    expect(await slides.render('a', 1, 1654, signal(), ROOM)).toEqual(new Uint8Array([1]));
    expect(await slides.render('a', 2, 827, signal(), ROOM)).toEqual(new Uint8Array([2]));
    // 720 points are 10 inches.
    expect(pdf.pictures.map((p) => [p.page, Math.round(p.dpi * 10) / 10])).toEqual([
      [1, 165.4],
      [2, 82.7],
    ]);
    expect(pdf.pictures.map((p) => p.bytes)).toEqual([ROOM, ROOM]);
    expect(pdf.opened).toBe(1);
    await slides.render('b', 1, 1654, signal(), ROOM);
    expect(pdf.opened).toBe(2);
    expect(pdf.openMost).toBe(1);
    await slides.close();
    expect(pdf.open).toBe(0);
  });

  it('read nothing from the core while the pen is down', async () => {
    const { core, state } = fakeCore();
    const pen = gate();
    const slides = exportSlides(pen.up, core);
    pen.set(true);
    const picture = slides.render('a', 1, 1654, signal(), ROOM);
    await tick();
    expect(state.reads).toBe(0);
    pen.set(false);
    await expect(picture).resolves.toBeDefined();
  });

  it('leave out a slide whose drawing ended the window, as the editor does', async () => {
    const { core } = fakeCore();
    const slides = exportSlides(up, core);
    const began = vi.spyOn(drawGuard, 'begin').mockReturnValueOnce(false);
    const ended = vi.spyOn(drawGuard, 'end');
    expect(await slides.render('a', 3, 1654, signal(), ROOM)).toBeUndefined();
    // The editor's key, so what one of them learned the other knows.
    expect(began).toHaveBeenCalledWith('a#3');
    expect(pdf.pictures).toEqual([]);
    expect(ended).not.toHaveBeenCalled();
    // The next slide goes on, marked while it is drawn.
    expect(await slides.render('a', 4, 1654, signal(), ROOM)).toBeDefined();
    expect(ended).toHaveBeenCalledWith('a#4');
    began.mockRestore();
    ended.mockRestore();
  });

  it('take the mark away when a slide fails, and go on with the next', async () => {
    const { core } = fakeCore();
    const slides = exportSlides(up, core);
    const ended = vi.spyOn(drawGuard, 'end');
    pdf.renderFails = [new Error('a broken page')];
    await expect(slides.render('a', 1, 1654, signal(), ROOM)).rejects.toThrow('a broken page');
    expect(ended).toHaveBeenCalledWith('a#1');
    ended.mockRestore();
    expect(await slides.render('a', 2, 1654, signal(), ROOM)).toBeDefined();
    expect(pdf.opened).toBe(1);
  });

  it('open the PDF afresh after a read failed, and a broken PDF only once', async () => {
    const { core } = fakeCore();
    const slides = exportSlides(up, core);
    // A read failed while the page was drawn: this document answers nothing any more.
    pdf.renderFails = [new PdfOpenError('unreadable', new Error('busy'), 'read')];
    await expect(slides.render('a', 1, 1654, signal(), ROOM)).rejects.toThrow();
    expect(pdf.open).toBe(0);
    expect(await slides.render('a', 2, 1654, signal(), ROOM)).toBeDefined();
    expect(pdf.opened).toBe(2);
    await slides.close();

    const { core: other, state } = fakeCore();
    const broken = exportSlides(up, other);
    pdf.openFails = [new PdfOpenError('unreadable')];
    await expect(broken.render('b', 1, 1654, signal(), ROOM)).rejects.toThrow();
    const reads = state.reads;
    await expect(broken.render('b', 2, 1654, signal(), ROOM)).rejects.toThrow();
    expect(state.reads).toBe(reads);
    await broken.close();
  });

  it('close a PDF that was still opening when the export was given up', async () => {
    const { core } = fakeCore();
    const pen = gate();
    const slides = exportSlides(pen.up, core);
    const stop = new AbortController();
    pen.set(true);
    const picture = slides.render('a', 1, 1654, stop.signal, ROOM);
    picture.catch(() => {});
    await tick();
    stop.abort();
    const closing = slides.close();
    pen.set(false);
    await closing;
    await expect(picture).rejects.toThrow();
    expect(pdf.open).toBe(0);
    expect(pdf.pictures).toEqual([]);
  });
});
