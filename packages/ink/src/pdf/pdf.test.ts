// PdfDocument against a stand-in for pdf.js that keeps pdf.js's own rules: a document takes the
// first renderer worker no other open document uses and draws on the main thread when there is
// none (display/renderer_worker_proxy, `RendererWorker.create`), and a page holds what it
// loaded until `cleanup()`. Review of PR 100: findings 8, 10, 12 and 13. A document that was
// given no `worker` takes the one of the `workerPort`, which every other such document shares,
// and destroys it with itself (display/api, `PDFDocumentLoadingTask.destroy`).

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { PdfSource } from './pdf';

interface FakePage {
  cleanup: ReturnType<typeof vi.fn>;
  /** The render task of the page's last `render`. */
  task: { onContinue: ((next: () => void) => void) | null; finish: () => void } | undefined;
  /** What the last `render` was asked for. */
  asked: { intent?: string; viewport: { width: number } } | undefined;
}

interface FakeDoc {
  /** The renderer worker pdf.js took for this document; undefined: it draws on the main thread. */
  port: object | undefined;
  range: { requestDataRange(begin: number, end: number): void };
  maxImageSize: number | undefined;
  canvasMaxAreaInBytes: number | undefined;
  BinaryDataFactory: unknown;
  pages: Map<number, FakePage>;
  destroyed: boolean;
}

const fake = vi.hoisted(() => ({
  docs: [] as FakeDoc[],
  used: new Set<object>(),
  /** What the next `getDocument` fails with. */
  failWith: undefined as unknown,
  options: { workerPort: null as object | null, rendererPorts: [] as object[] },
  /** pdf.js's parser workers by their port. */
  parsers: new Map<
    object | null,
    { destroyed: boolean; _pendingDestroy?: boolean; destroy(): void }
  >(),
}));

vi.mock('pdfjs-dist/legacy/build/pdf.mjs', () => {
  class PDFDataRangeTransport {
    onDataRange(): void {}
    abort(): void {}
  }
  class PasswordException extends Error {}
  class PDFWorker {
    destroyed = false;
    _pendingDestroy?: boolean;
    readonly #port: object | null;
    constructor(port: object | null) {
      this.#port = port;
      fake.parsers.set(port, this);
    }
    static create({ port }: { port: object | null }) {
      const shared = fake.parsers.get(port);
      if (shared?._pendingDestroy) {
        throw new Error('PDFWorker.create - the worker is being destroyed.');
      }
      return shared ?? new PDFWorker(port);
    }
    destroy(): void {
      this.destroyed = true;
      fake.parsers.delete(this.#port);
    }
  }
  const turn = () => new Promise((resolve) => setTimeout(resolve, 0));
  const getDocument = (params: {
    range: FakeDoc['range'];
    maxImageSize?: number;
    canvasMaxAreaInBytes?: number;
    BinaryDataFactory?: unknown;
    worker?: PDFWorker;
  }) => {
    // Only a worker pdf.js looked up itself goes with the document.
    const own = params.worker ? undefined : PDFWorker.create({ port: fake.options.workerPort });
    const worker = params.worker ?? own;
    const port = fake.options.rendererPorts.find((p) => !fake.used.has(p));
    if (port) fake.used.add(port);
    const doc: FakeDoc = {
      port,
      range: params.range,
      maxImageSize: params.maxImageSize,
      canvasMaxAreaInBytes: params.canvasMaxAreaInBytes,
      BinaryDataFactory: params.BinaryDataFactory,
      pages: new Map(),
      destroyed: false,
    };
    fake.docs.push(doc);
    const failure = fake.failWith;
    fake.failWith = undefined;
    const proxy = {
      numPages: 3,
      getPage: (index: number) => {
        // A destroyed document answers nothing any more.
        if (doc.destroyed) return new Promise(() => {});
        let page = doc.pages.get(index);
        if (!page) {
          page = { cleanup: vi.fn(() => true), task: undefined, asked: undefined };
          doc.pages.set(index, page);
        }
        const own = page;
        return Promise.resolve({
          getViewport: ({ scale }: { scale: number }) => ({
            width: 800 * scale,
            height: 600 * scale,
          }),
          getTextContent: () => Promise.resolve({ items: [] }),
          cleanup: own.cleanup,
          render: (params: NonNullable<FakePage['asked']>) => {
            own.asked = params;
            let finish = (): void => {};
            const promise = new Promise<void>((resolve) => {
              finish = resolve;
            });
            const task = { promise, cancel: () => {}, onContinue: null, finish };
            own.task = task;
            return task;
          },
        });
      },
    };
    // Two turns: the parser answers later than a document that closes meanwhile is gone.
    const opening = turn()
      .then(turn)
      .then(() => {
        if (worker?.destroyed) throw new Error('Worker was destroyed');
        if (failure !== undefined) throw failure as Error;
        return proxy;
      });
    return {
      promise: opening,
      destroy: async () => {
        doc.destroyed = true;
        if (own) own._pendingDestroy = true;
        await turn();
        if (port) fake.used.delete(port);
        own?.destroy();
      },
    };
  };
  return {
    GlobalWorkerOptions: fake.options,
    PDFWorker,
    PDFDataRangeTransport,
    PasswordException,
    getDocument,
  };
});

/** Workers the module started, by the file they run. */
let started: string[] = [];

const source = (read: PdfSource['read'] = () => Promise.resolve(new Uint8Array(8))): PdfSource => ({
  size: 1000,
  read,
});

async function load() {
  vi.resetModules();
  return import('./pdf');
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(() => {
  started = [];
  fake.docs.length = 0;
  fake.used.clear();
  fake.failWith = undefined;
  fake.options.workerPort = null;
  fake.options.rendererPorts = [];
  fake.parsers.clear();
  vi.stubGlobal('Worker', function FakeWorker(url: URL | string) {
    started.push(String(url).includes('renderer') ? 'renderer' : 'parser');
  });
  vi.stubGlobal('OffscreenCanvas', function FakeOffscreenCanvas() {});
  vi.stubGlobal('document', { createElement: () => ({ width: 0, height: 0 }) });
  vi.stubGlobal('createImageBitmap', () => Promise.resolve({ close() {} }));
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('renderer workers (finding 12)', () => {
  it('gives every PDF that is open at the same time a renderer worker of its own', async () => {
    const { PdfDocument } = await load();
    const a = await PdfDocument.open(source());
    const b = await PdfDocument.open(source());
    const c = await PdfDocument.open(source());
    const ports = fake.docs.map((d) => d.port);
    // None draws on the main thread, and no two share a worker.
    expect(ports.every((p) => p !== undefined)).toBe(true);
    expect(new Set(ports).size).toBe(3);
    expect(started.filter((s) => s === 'parser').length).toBe(1);
    expect(PdfDocument.stats()).toEqual({ open: 3, renderers: 3 });
    await Promise.all([a.close(), b.close(), c.close()]);
    expect(PdfDocument.stats()).toEqual({ open: 0, renderers: 3 });
  });

  it('starts no further worker for a PDF that opens after another closed', async () => {
    const { PdfDocument } = await load();
    for (let i = 0; i < 20; i++) {
      const doc = await PdfDocument.open(source());
      expect(fake.docs.at(-1)?.port).toBeDefined();
      await doc.close();
    }
    expect(started.filter((s) => s === 'renderer').length).toBe(1);
  });

  it('gives the worker back when a PDF fails to open', async () => {
    const { PdfDocument, PdfOpenError } = await load();
    for (let i = 0; i < 5; i++) {
      fake.failWith = new Error('not a PDF');
      await expect(PdfDocument.open(source())).rejects.toBeInstanceOf(PdfOpenError);
      // pdf.js tears the document down a moment after it failed.
      await tick();
    }
    expect(PdfDocument.stats()).toEqual({ open: 0, renderers: 1 });
    await PdfDocument.open(source());
    expect(fake.docs.at(-1)?.port).toBeDefined();
  });

  it('starts four renderer workers at most', async () => {
    const { PdfDocument } = await load();
    for (let i = 0; i < 6; i++) await PdfDocument.open(source());
    expect(started.filter((s) => s === 'renderer').length).toBe(4);
  });
});

describe('the parser worker every PDF of the window shares', () => {
  // The way back from the editor: it closes its PDFs while the lecture's preview opens the same
  // file. The preview stayed blank, because the closing PDF took pdf.js's worker with it.
  it('opens a PDF while another one closes', async () => {
    const { PdfDocument } = await load();
    const editor = await PdfDocument.open(source());
    const closing = editor.close();
    const preview = await PdfDocument.open(source());
    await closing;
    await expect(preview.pageSize(1)).resolves.toEqual({ w: 800, h: 600 });
    expect(PdfDocument.stats().open).toBe(1);
  });

  it('keeps a PDF opening when another one closes meanwhile', async () => {
    const { PdfDocument } = await load();
    const editor = await PdfDocument.open(source());
    const opening = PdfDocument.open(source());
    while (fake.docs.length < 2) await Promise.resolve();
    const closing = editor.close();
    const preview = await opening;
    await closing;
    await expect(preview.pageSize(1)).resolves.toEqual({ w: 800, h: 600 });
    // One parser for the window, as before.
    expect(started.filter((s) => s === 'parser').length).toBe(1);
  });
});

describe('what a page holds (finding 13)', () => {
  it('cleans a page up after it was drawn', async () => {
    const { PdfDocument } = await load();
    const doc = await PdfDocument.open(source());
    const drawing = doc.render(2, 400);
    await tick();
    const page = fake.docs[0]?.pages.get(2);
    expect(page?.cleanup).not.toHaveBeenCalled();
    page?.task?.finish();
    await drawing;
    expect(page?.cleanup).toHaveBeenCalledTimes(1);
  });

  it('cleans a page up after its text was read', async () => {
    const { PdfDocument } = await load();
    const doc = await PdfDocument.open(source());
    await doc.text(1);
    expect(fake.docs[0]?.pages.get(1)?.cleanup).toHaveBeenCalledTimes(1);
  });
});

describe("the export's slide pictures", () => {
  it('are drawn as for print, so a hidden window draws them too, at the dots per inch asked for', async () => {
    const { PdfDocument } = await load();
    const png = new Uint8Array([137, 80, 78, 71]);
    vi.stubGlobal('document', {
      createElement: () => ({
        width: 0,
        height: 0,
        toBlob: (done: (blob: Blob) => void, type: string) => done(new Blob([png], { type })),
      }),
    });
    const doc = await PdfDocument.open(source());
    // The stand-in's page is 800 points wide.
    const drawing = doc.renderPagePicture(1, (1654 / 800) * 72);
    await tick();
    const page = fake.docs[0]?.pages.get(1);
    // pdf.js waits for an animation frame between the pieces of a page drawn for display, and a
    // hidden window gets none.
    expect(page?.asked?.intent).toBe('print');
    expect(Math.round(page?.asked?.viewport.width ?? 0)).toBe(1654);
    page?.task?.finish();
    expect(await drawing).toEqual(png);
    // The editor's own pictures stay as they are.
    const shown = doc.render(2, 400);
    await tick();
    expect(fake.docs[0]?.pages.get(2)?.asked?.intent).toBe('display');
    fake.docs[0]?.pages.get(2)?.task?.finish();
    await shown;
  });

  const KB = 1024;
  /**
   * The picture chosen for a page whose PNG and JPEGs have these sizes: its type and quality, and
   * what was encoded on the way.
   */
  async function chosen(png: number, jpegs: Record<number, number>, bytes?: number) {
    const { PdfDocument } = await load();
    const encoded: string[] = [];
    vi.stubGlobal('document', {
      createElement: () => ({
        width: 0,
        height: 0,
        toBlob: (done: (blob: Blob) => void, type: string, quality?: number) => {
          encoded.push(quality === undefined ? type : `${type} ${quality}`);
          const size = type === 'image/png' ? png : (jpegs[quality ?? 1] ?? 0);
          const data = new Uint8Array(size);
          data[0] = encoded.length;
          done(new Blob([data], { type }));
        },
      }),
    });
    const doc = await PdfDocument.open(source());
    const drawing = doc.renderPagePicture(1, 200, bytes);
    await tick();
    fake.docs.at(-1)?.pages.get(1)?.task?.finish();
    const picture = await drawing;
    return { picture: encoded[(picture[0] ?? 0) - 1], size: picture.length, encoded };
  }

  it('stay PNG where that is small, and become JPEG where it is far smaller', async () => {
    // Sizes as measured at 200 dpi (plan, 24.12.2026). A page of text.
    expect(await chosen(864 * KB, {})).toMatchObject({
      picture: 'image/png',
      encoded: ['image/png'],
    });
    // A scanned page.
    expect(await chosen(7642 * KB, { 0.85: 1161 * KB, 0.7: 749 * KB })).toMatchObject({
      picture: 'image/jpeg 0.85',
      encoded: ['image/png', 'image/jpeg 0.85'],
    });
    // Small print: as large in both, and only the PNG is exact.
    expect(await chosen(1303 * KB, { 0.85: 1203 * KB })).toMatchObject({ picture: 'image/png' });
  });

  it('give up quality before the export has to give up pixels', async () => {
    const scan = { 0.85: 1161 * KB, 0.7: 749 * KB };
    expect(await chosen(7642 * KB, scan, 983 * KB)).toMatchObject({
      picture: 'image/jpeg 0.7',
      size: 749 * KB,
    });
    // Nothing fits: the smallest there is, so the export knows how much narrower to go.
    expect(await chosen(7642 * KB, scan, 500 * KB)).toMatchObject({ picture: 'image/jpeg 0.7' });
    expect(await chosen(1303 * KB, { 0.85: 1339 * KB, 0.7: 1017 * KB }, 983 * KB)).toMatchObject({
      picture: 'image/jpeg 0.7',
    });
    // Also a small PNG gives way when the export has many slides.
    expect(await chosen(864 * KB, { 0.85: 841 * KB, 0.7: 642 * KB }, 700 * KB)).toMatchObject({
      picture: 'image/jpeg 0.7',
    });
  });

  it('are encoded only while the pen is up', async () => {
    const { PdfDocument } = await load();
    let down = false;
    const waiting: (() => void)[] = [];
    const up = () => (down ? new Promise<void>((r) => waiting.push(r)) : Promise.resolve());
    const encoded: string[] = [];
    vi.stubGlobal('document', {
      createElement: () => ({
        width: 0,
        height: 0,
        toBlob: (done: (blob: Blob) => void, type: string) => {
          encoded.push(type);
          // The pen comes down while the page is encoded.
          down = true;
          done(new Blob([new Uint8Array(type === 'image/png' ? 4096 * KB : KB)], { type }));
        },
      }),
    });
    const doc = await PdfDocument.open(source(), { ready: up });
    const drawing = doc.renderPagePicture(1, 200);
    await tick();
    fake.docs[0]?.pages.get(1)?.task?.finish();
    await vi.waitFor(() => expect(waiting).toHaveLength(1));
    expect(encoded).toEqual(['image/png']);
    down = false;
    waiting.splice(0).forEach((go) => go());
    expect((await drawing).length).toBe(KB);
    expect(encoded).toEqual(['image/png', 'image/jpeg']);
  });

  it('can be got ready before the first PDF opens', async () => {
    const { PdfDocument } = await load();
    await PdfDocument.prepare();
    expect(started).toContain('parser');
    expect(PdfDocument.stats().open).toBe(0);
    await PdfDocument.open(source());
    expect(started).toEqual(['parser', 'renderer']);
  });
});

describe('the pen gate (finding 8)', () => {
  /** A gate as the editor's: closed while the pen is down. */
  function gate() {
    let down = false;
    let waiting: (() => void)[] = [];
    return {
      set(next: boolean) {
        down = next;
        if (!down) for (const go of waiting.splice(0)) go();
        waiting = [];
      },
      up: () => (down ? new Promise<void>((resolve) => waiting.push(resolve)) : Promise.resolve()),
    };
  }

  it('reads no byte of the file while the pen is down, and reads on at the lift', async () => {
    const { PdfDocument } = await load();
    const pen = gate();
    const read = vi.fn(() => Promise.resolve(new Uint8Array(100)));
    await PdfDocument.open(source(read), { ready: pen.up });
    const range = fake.docs[0]?.range;
    range?.requestDataRange(0, 100);
    await tick();
    expect(read).toHaveBeenCalledTimes(1);
    // The pen comes down; pdf.js, drawing a page that began before, asks for more.
    pen.set(true);
    range?.requestDataRange(100, 200);
    range?.requestDataRange(200, 300);
    await tick();
    expect(read).toHaveBeenCalledTimes(1);
    pen.set(false);
    await tick();
    expect(read).toHaveBeenCalledTimes(3);
  });

  it('starts no page and draws no further piece on the main thread while the pen is down', async () => {
    const { PdfDocument } = await load();
    const pen = gate();
    const doc = await PdfDocument.open(source(), { ready: pen.up });
    pen.set(true);
    const waiting = doc.render(1, 400);
    await tick();
    // Not started: pdf.js was not asked for the page.
    expect(fake.docs[0]?.pages.get(1)).toBeUndefined();
    pen.set(false);
    await tick();
    const task = fake.docs[0]?.pages.get(1)?.task;
    expect(task).toBeDefined();
    // pdf.js pauses between pieces and asks to go on; under the pen it waits.
    pen.set(true);
    const next = vi.fn();
    task?.onContinue?.(next);
    await tick();
    expect(next).not.toHaveBeenCalled();
    pen.set(false);
    await tick();
    expect(next).toHaveBeenCalledTimes(1);
    task?.finish();
    await expect(waiting).resolves.toBeDefined();
  });
});

describe('why a PDF did not open (finding 10)', () => {
  it('tells a file that is broken from a read that failed', async () => {
    const { PdfDocument, PdfOpenError } = await load();
    fake.failWith = new Error('Invalid PDF structure.');
    const broken = await PdfDocument.open(source()).catch((e: unknown) => e);
    expect(broken).toBeInstanceOf(PdfOpenError);
    expect((broken as InstanceType<typeof PdfOpenError>).permanent).toBe(true);

    // The core is busy: the read fails, the file is fine.
    const doc = await PdfDocument.open(source(() => Promise.reject(new Error('busy'))));
    fake.docs.at(-1)?.range.requestDataRange(0, 100);
    await tick();
    const failed = await doc.pageSize(1).catch((e: unknown) => e);
    expect(failed).toBeInstanceOf(PdfOpenError);
    expect((failed as InstanceType<typeof PdfOpenError>).permanent).toBe(false);
  });
});

describe('images without a limit (security review of 23 December 2026)', () => {
  it('has pdf.js leave out an image that would take gigabytes', async () => {
    const { PdfDocument, PDF_IMAGE_MAX } = await load();
    const doc = await PdfDocument.open(source());
    expect(fake.docs.at(-1)?.maxImageSize).toBe(PDF_IMAGE_MAX);
    // An A3 scan at 600 dpi still shows; as RGBA the largest image stays below 300 MB.
    expect(PDF_IMAGE_MAX).toBeGreaterThan(9921 * 7016);
    expect(PDF_IMAGE_MAX * 4).toBeLessThan(300_000_000);
    await doc.close();
  });

  it('has pdf.js make an image smaller that has more pixels than any slide shows', async () => {
    const { PdfDocument, PDF_IMAGE_AREA } = await load();
    const doc = await PdfDocument.open(source());
    expect(fake.docs.at(-1)?.canvasMaxAreaInBytes).toBe(4 * PDF_IMAGE_AREA);
    // An A4 page at 400 dpi keeps every pixel, and the canvas of an iPad holds the image.
    expect(PDF_IMAGE_AREA).toBeGreaterThan(3307 * 4677);
    expect(PDF_IMAGE_AREA).toBeLessThanOrEqual(16_777_216);
    await doc.close();
  });
});

describe('the files pdf.js needs besides its code (issue 88)', () => {
  it('come from the app itself, not from an address', async () => {
    const { PdfDocument } = await load();
    const { PdfData } = await import('./data');
    const doc = await PdfDocument.open(source());
    expect(fake.docs.at(-1)?.BinaryDataFactory).toBe(PdfData);
    await doc.close();
  });
});
