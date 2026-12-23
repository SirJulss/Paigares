// PdfDocument against a stand-in for pdf.js that keeps pdf.js's own rules: a document takes the
// first renderer worker no other open document uses and draws on the main thread when there is
// none (display/renderer_worker_proxy, `RendererWorker.create`), and a page holds what it
// loaded until `cleanup()`. Review of PR 100: findings 8, 10, 12 and 13.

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
  pages: Map<number, FakePage>;
  destroyed: boolean;
}

const fake = vi.hoisted(() => ({
  docs: [] as FakeDoc[],
  used: new Set<object>(),
  /** What the next `getDocument` fails with. */
  failWith: undefined as unknown,
  options: { workerPort: null as object | null, rendererPorts: [] as object[] },
}));

vi.mock('pdfjs-dist/legacy/build/pdf.mjs', () => {
  class PDFDataRangeTransport {
    onDataRange(): void {}
    abort(): void {}
  }
  class PasswordException extends Error {}
  const getDocument = (params: { range: FakeDoc['range']; maxImageSize?: number }) => {
    const port = fake.options.rendererPorts.find((p) => !fake.used.has(p));
    if (port) fake.used.add(port);
    const doc: FakeDoc = {
      port,
      range: params.range,
      maxImageSize: params.maxImageSize,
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
    return {
      promise: failure === undefined ? Promise.resolve(proxy) : Promise.reject(failure),
      destroy: () => {
        doc.destroyed = true;
        if (port) fake.used.delete(port);
        return Promise.resolve();
      },
    };
  };
  return {
    GlobalWorkerOptions: fake.options,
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
    }
    await tick();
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
    const drawing = doc.renderPagePng(1, (1654 / 800) * 72);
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
});
