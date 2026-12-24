// PDFs through pdf.js (ADR-0041: the core never parses a PDF, pdf.js in the webview does). One
// module for everyone who reads a PDF in the UI: the import (page count, page sizes and the text
// of every page), the editor's slide backgrounds and the export's slide pictures
// (`render`, `renderPagePicture`).
//
// pdf.js parses in its own worker and, where the webview has OffscreenCanvas, draws in a second
// one; the main thread only shows the result. The bytes come in ranges from a `PdfSource`: the
// core's `pdf.read` for a granted file or `blob.read` for a stored PDF, so the UI never names a
// path (ADR-0017) and never holds a whole large file at once.

import type * as PdfJsModule from 'pdfjs-dist';
import type { PDFDocumentLoadingTask, PDFDocumentProxy, PDFPageProxy, PDFWorker } from 'pdfjs-dist';

type PdfJs = typeof PdfJsModule;

let library: Promise<PdfJs> | undefined;

/**
 * pdf.js, loaded the first time a PDF is opened: it stays out of the app's start.
 *
 * The legacy build, here and in both workers: the modern one calls `Map.getOrInsertComputed`
 * and other methods of 2025 without a fallback, and the webviews the app runs in (WebKitGTK
 * 2.4x, Safari 16, Chrome 111: `packages/ui/vite.config.ts`) do not have them. There every PDF
 * failed to open. The legacy build brings its own.
 */
function pdfjs(): Promise<PdfJs> {
  library ??= import('pdfjs-dist/legacy/build/pdf.mjs');
  return library;
}

/** Where pdf.js reads a PDF from, in ranges. */
export interface PdfSource {
  /** Bytes of the whole file. */
  readonly size: number;
  /** The file's first bytes, where they were read already (pdf.js starts with them). */
  readonly initial?: Uint8Array;
  /** The bytes from `offset`, at most `len` of them; fewer at the end of the file. */
  read(offset: number, len: number): Promise<Uint8Array>;
}

/** Bytes per range request (plan: 256 KiB pieces, also on Android). */
export const PDF_CHUNK = 256 * 1024;

/**
 * The largest image of a PDF that is drawn, in pixels; pdf.js leaves out a larger one and draws
 * the rest of the page. An A3 scan at 600 dpi has 70 million. Without a limit a small file could
 * ask for gigabytes and end the window (security review of 23 December 2026).
 */
export const PDF_IMAGE_MAX = 72_000_000;

/**
 * The pixels a decoded image keeps; pdf.js makes a larger one smaller, a JPEG 2000 one already
 * while it decodes. 4096 × 4096 is what the canvas of every webview holds (the iPad's no more),
 * and an A4 page keeps 416 dpi, where a slide is drawn at most 4096 px wide. Needed beside
 * {@link PDF_IMAGE_MAX}, which goes by the size the PDF states: a JPEG 2000 image may have
 * another, and a file of 4 KB with 256 million pixels took 6 GB (measured 24 December 2026).
 */
export const PDF_IMAGE_AREA = 4096 * 4096;

/**
 * A page's PNG up to this many bytes is taken as it is. At 200 dpi an A4 page of text has
 * 0.7 to 0.9 MB, one of small print 1.3 MB, a scan or a photo 6.5 to 7.8 MB (plan, 24.12.2026).
 */
const PNG_ENOUGH = 1024 * 1024;

/**
 * The qualities of the JPEG that stands in for a larger PNG, best first. At 0.85 the letters of a
 * scan keep 99.8 % of the contrast of their edges, at 0.7 still 99 %; as a PNG of no more bytes
 * the page would be about 630 px wide and keep less than a third.
 */
const JPEG_QUALITIES = [0.85, 0.7];

/** A page's size as shown (crop box and rotation applied), in points. */
export interface PdfPageSize {
  w: number;
  h: number;
}

/** One line of text, as `search.set_pdf_text` takes it: points from the page's top left. */
export interface PdfTextLine {
  text: string;
  rect: [number, number, number, number];
}

/** Why a PDF cannot be opened. */
export type PdfOpenFailure = 'encrypted' | 'unreadable';

/** A PDF pdf.js could not open: `encrypted` asks for a password, `unreadable` is everything else. */
export class PdfOpenError extends Error {
  readonly reason: PdfOpenFailure;
  /**
   * Whether the file itself is at fault, so that trying again cannot help. False when a read
   * of its bytes failed (the core was busy, the grant ran out): the same file may open the
   * next time.
   */
  readonly permanent: boolean;

  constructor(reason: PdfOpenFailure, cause?: unknown, origin: 'file' | 'read' = 'file') {
    super(reason === 'encrypted' ? 'the PDF needs a password' : 'the PDF cannot be read');
    this.name = 'PdfOpenError';
    this.reason = reason;
    this.permanent = origin === 'file';
    if (cause !== undefined) this.cause = cause;
  }
}

/** What {@link PdfDocument.open} may be told. */
export interface PdfOpenOptions {
  /**
   * Awaited before every read of the source and before every further piece of a page that
   * pdf.js draws on the main thread. The editor passes the pen gate: while the pen is down
   * nothing calls the core (CLAUDE.md, module rules), also not a page that began to draw
   * before, and nothing draws against the pen. Once it resolves the work goes on, so the
   * page still arrives.
   */
  ready?: () => Promise<void>;
  /**
   * Gives the file up: pdf.js stops its work on it, also while a read of the source has not
   * answered, and whatever waits on the document fails.
   */
  signal?: AbortSignal;
}

/** Renderer workers at most: the editor keeps three PDFs open, the import one more. */
const RENDERERS_MAX = 4;

let parser: PDFWorker | undefined;
/** pdf.js's renderer workers: it gives one to each open document and takes none twice. */
const renderers: Worker[] = [];
/** PDFs open or opening now: each holds a renderer worker while there are enough. */
let openDocuments = 0;

/**
 * Starts pdf.js's parser worker once per window and answers it, and makes sure a renderer worker
 * is free for the document about to open.
 *
 * The parser belongs to the window, so every document is handed it. A document that finds it
 * through `GlobalWorkerOptions.workerPort` destroys it when it closes, together with whatever
 * another document is opening just then: on the way back from the editor the lecture's preview
 * could stay blank.
 *
 * pdf.js draws a document in a renderer worker only when it finds one that no other open
 * document uses (`GlobalWorkerOptions.rendererPorts`: "one document per worker"); with a single
 * one the second PDF of a lecture, and every slide while an import still held its file, was
 * drawn on the main thread (review of PR 100, finding 12). A renderer worker only where
 * OffscreenCanvas can draw; pdf.js falls back to the main thread by itself when it cannot use
 * one.
 */
function startWorkers(lib: PdfJs): PDFWorker {
  parser ??= lib.PDFWorker.create({
    port: new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' }),
  });
  if (typeof OffscreenCanvas === 'undefined') return parser;
  if (renderers.length > openDocuments || renderers.length >= RENDERERS_MAX) return parser;
  renderers.push(new Worker(new URL('./renderer-worker.ts', import.meta.url), { type: 'module' }));
  // A new array: pdf.js reads the list when a document opens.
  lib.GlobalWorkerOptions.rendererPorts = [...renderers];
  return parser;
}

/**
 * A range transport that feeds pdf.js the ranges it asks for from a `PdfSource`. A read that
 * fails or comes back short calls `fail`: pdf.js itself would wait for that range for ever.
 */
function transport(lib: PdfJs, source: PdfSource, fail: (reason: unknown) => void) {
  class SourceTransport extends lib.PDFDataRangeTransport {
    #aborted = false;

    override requestDataRange(begin: number, end: number): void {
      void this.#fill(begin, end);
    }

    /** Reads the range in pieces (a call answers at most 4 MiB) and hands it over whole:
     * pdf.js matches the answer to its request by `begin`. */
    async #fill(begin: number, end: number): Promise<void> {
      const pieces: Uint8Array[] = [];
      let at = begin;
      try {
        while (at < end && !this.#aborted) {
          const chunk = await source.read(at, end - at);
          if (chunk.length === 0) throw new Error('the file ended before the range');
          pieces.push(chunk);
          at += chunk.length;
        }
      } catch (error) {
        if (!this.#aborted) fail(error);
        return;
      }
      if (this.#aborted) return;
      if (pieces.length === 1 && pieces[0]) {
        this.onDataRange(begin, pieces[0]);
        return;
      }
      const whole = new Uint8Array(at - begin);
      let offset = 0;
      for (const piece of pieces) {
        whole.set(piece, offset);
        offset += piece.length;
      }
      this.onDataRange(begin, whole);
    }

    override abort(): void {
      this.#aborted = true;
      super.abort();
    }
  }
  return new SourceTransport(source.size, source.initial ?? null);
}

/** An open PDF. Close it with {@link PdfDocument.close} when it is not needed any more. */
export class PdfDocument {
  readonly #task: PDFDocumentLoadingTask;
  readonly #doc: PDFDocumentProxy;
  /** Rejects once a read of the file failed: every call that waits on pdf.js then fails too. */
  readonly #failed: Promise<never>;
  readonly #ready: (() => Promise<void>) | undefined;
  #closed = false;

  private constructor(
    task: PDFDocumentLoadingTask,
    doc: PDFDocumentProxy,
    failed: Promise<never>,
    ready: (() => Promise<void>) | undefined,
  ) {
    this.#task = task;
    this.#doc = doc;
    this.#failed = failed;
    this.#ready = ready;
  }

  /** `promise`, or the failure of a read the file needed: as unreadable. */
  #guard<T>(promise: Promise<T>): Promise<T> {
    return Promise.race([promise, this.#failed]);
  }

  /**
   * Loads pdf.js and starts its workers, so that the first PDF opens without waiting for them:
   * for a caller that has only so long (the export's slides).
   */
  static async prepare(): Promise<void> {
    startWorkers(await pdfjs());
  }

  /**
   * Opens a PDF. Fails with {@link PdfOpenError}: `encrypted` for a PDF that asks for a
   * password, `unreadable` for anything pdf.js cannot read (not a PDF, broken, truncated).
   */
  static async open(source: PdfSource, options: PdfOpenOptions = {}): Promise<PdfDocument> {
    const { ready, signal } = options;
    // `PdfData` comes with it, so its list of files is not in the app's start either.
    const [lib, { PdfData }] = await Promise.all([pdfjs(), import('./data')]);
    signal?.throwIfAborted();
    const gated: PdfSource = ready
      ? {
          size: source.size,
          ...(source.initial ? { initial: source.initial } : {}),
          read: async (offset, len) => {
            await ready();
            return source.read(offset, len);
          },
        }
      : source;
    let reject: (reason: unknown) => void = () => {};
    const failed = new Promise<never>((_, no) => {
      reject = no;
    });
    // Nobody may be waiting when a late read fails.
    failed.catch(() => {});
    // A read can fail before getDocument returns, so the task is looked up when it does.
    const loading: { task?: PDFDocumentLoadingTask } = {};
    const fail = (reason: unknown) => {
      reject(new PdfOpenError('unreadable', reason, 'read'));
      void loading.task?.destroy();
    };
    // From here to the end of `close` this document counts as open: pdf.js takes a renderer
    // worker for it inside `getDocument` and gives it back when its task is destroyed.
    const worker = startWorkers(lib);
    openDocuments += 1;
    const task = lib.getDocument({
      worker,
      range: transport(lib, gated, fail),
      rangeChunkSize: PDF_CHUNK,
      disableAutoFetch: true,
      disableStream: true,
      // No fetch from the page (CSP `connect-src`): fonts the PDF does not embed come from the
      // system, and the decoders and symbol fonts from the app's own scripts.
      useSystemFonts: true,
      useWorkerFetch: false,
      BinaryDataFactory: PdfData,
      stopAtErrors: false,
      maxImageSize: PDF_IMAGE_MAX,
      canvasMaxAreaInBytes: 4 * PDF_IMAGE_AREA,
    });
    loading.task = task;
    signal?.addEventListener('abort', () => fail(signal.reason), { once: true });
    try {
      return new PdfDocument(task, await Promise.race([task.promise, failed]), failed, ready);
    } catch (error) {
      void task.destroy().finally(() => {
        openDocuments -= 1;
      });
      if (error instanceof PdfOpenError) throw error;
      if (error instanceof lib.PasswordException) throw new PdfOpenError('encrypted', error);
      throw new PdfOpenError('unreadable', error);
    }
  }

  /** Pages of the PDF. */
  get pages(): number {
    return this.#doc.numPages;
  }

  /** Page `index` (from 1). pdf.js keeps its proxies itself; what a page loaded goes in {@link #done}. */
  #page(index: number): Promise<PDFPageProxy> {
    return this.#guard(this.#doc.getPage(index));
  }

  /**
   * Gives back what pdf.js holds for a page once it was used: its operator list and its decoded
   * images, megabytes per slide. Without this they stayed for every slide ever viewed until
   * the PDF closed (review of PR 100, finding 13). pdf.js refuses while the page is still
   * being drawn for someone else, and cleans up when that one is done here.
   */
  #done(page: PDFPageProxy): void {
    try {
      page.cleanup();
    } catch {
      // A page that is being torn down with its document needs no cleaning.
    }
  }

  /** The size of page `index` (from 1) as pdf.js shows it, in points. */
  async pageSize(index: number): Promise<PdfPageSize> {
    const viewport = (await this.#page(index)).getViewport({ scale: 1 });
    return { w: viewport.width, h: viewport.height };
  }

  /** PDFs open or opening in this window, and the renderer workers started for them. */
  static stats(): { open: number; renderers: number } {
    return { open: openDocuments, renderers: renderers.length };
  }

  /**
   * The text of page `index` (from 1) as lines: items on one baseline join into one line, and
   * an empty page gives no line. Points from the page's top left, as shown.
   */
  async text(index: number): Promise<PdfTextLine[]> {
    const page = await this.#page(index);
    const viewport = page.getViewport({ scale: 1 });
    let content;
    try {
      content = await this.#guard(page.getTextContent());
    } finally {
      this.#done(page);
    }
    const lines: { text: string; x0: number; y0: number; x1: number; y1: number }[] = [];
    let current: (typeof lines)[number] | undefined;
    for (const item of content.items) {
      if (!('str' in item)) continue;
      const [, , , , e = 0, f = 0] = item.transform as number[];
      // The item's box in the viewport: its baseline at (e, f), its height above it.
      const [x, y] = viewport.convertToViewportPoint(e, f) as [number, number];
      const height = Math.abs(item.height) || 1;
      const box = { x0: x, y0: y - height, x1: x + Math.abs(item.width), y1: y };
      const text = item.str;
      const sameLine =
        current !== undefined &&
        Math.abs(current.y1 - box.y1) < height * 0.5 &&
        box.x0 >= current.x0 - height;
      if (current && sameLine) {
        const gap = box.x0 - current.x1;
        current.text += (gap > height * 0.2 && !current.text.endsWith(' ') ? ' ' : '') + text;
        current.x1 = Math.max(current.x1, box.x1);
        current.y0 = Math.min(current.y0, box.y0);
      } else if (text.trim() !== '') {
        current = { text, ...box };
        lines.push(current);
      }
      if (item.hasEOL) current = undefined;
    }
    return lines
      .map((l) => ({
        text: l.text.replace(/\s+/g, ' ').trim(),
        rect: [Math.round(l.x0), Math.round(l.y0), Math.round(l.x1), Math.round(l.y1)] as [
          number,
          number,
          number,
          number,
        ],
      }))
      .filter((l) => l.text !== '');
  }

  /**
   * Draws page `index` (from 1) `width` device px wide, white under the page as on paper. The
   * picture keeps the page's aspect ratio. `signal` cancels a render that is no longer wanted.
   */
  async render(index: number, width: number, signal?: AbortSignal): Promise<ImageBitmap> {
    const canvas = await this.#draw(index, width, signal, 'display');
    try {
      return await createImageBitmap(canvas);
    } finally {
      canvas.width = 0;
      canvas.height = 0;
    }
  }

  /**
   * `print` draws a page without waiting for animation frames, which a hidden window does not
   * get: where pdf.js draws on the main thread, a page for `display` would never be done there.
   */
  async #draw(
    index: number,
    width: number,
    signal: AbortSignal | undefined,
    intent: 'display' | 'print',
  ): Promise<HTMLCanvasElement> {
    signal?.throwIfAborted();
    await this.#ready?.();
    signal?.throwIfAborted();
    const page = await this.#page(index);
    signal?.throwIfAborted();
    const unscaled = page.getViewport({ scale: 1 });
    const scale = Math.max(1, Math.round(width)) / unscaled.width;
    const viewport = page.getViewport({ scale });
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(viewport.width));
    canvas.height = Math.max(1, Math.round(viewport.height));
    // pdf.js paints the page white under its content, as on paper.
    const task = page.render({ canvas, viewport, intent });
    const ready = this.#ready;
    if (ready) {
      // Where pdf.js draws on the main thread it does so in pieces: the next one waits for the
      // pen to lift.
      task.onContinue = (next: () => void) => {
        void ready().then(next);
      };
    }
    const cancel = () => task.cancel();
    signal?.addEventListener('abort', cancel, { once: true });
    try {
      await this.#guard(task.promise);
    } catch (error) {
      task.cancel();
      throw error;
    } finally {
      signal?.removeEventListener('abort', cancel);
      this.#done(page);
    }
    signal?.throwIfAborted();
    return canvas;
  }

  /**
   * Page `index` (from 1) as a picture at `dpi` dots per inch (the export's slides: 200 dpi), for
   * the core to embed, also while the window is hidden. Answers the bytes of a PNG, which keeps
   * text exact, or of a JPEG where a large PNG shrinks to half or less (scans, photos, colour
   * gradients). `bytes` is what the picture should take: above it a JPEG of lower quality comes
   * first, as that costs less sharpness than fewer pixels, and else the smallest there is.
   */
  async renderPagePicture(
    index: number,
    dpi: number,
    bytes = Infinity,
    signal?: AbortSignal,
  ): Promise<Uint8Array> {
    const size = await this.pageSize(index);
    const canvas = await this.#draw(index, (size.w / 72) * dpi, signal, 'print');
    const encode = async (type: string, quality?: number): Promise<Blob> => {
      // Encoding may run on the main thread, so it waits for the pen like the drawing.
      await this.#ready?.();
      signal?.throwIfAborted();
      const blob = await new Promise<Blob | null>((resolve) =>
        canvas.toBlob(resolve, type, quality),
      );
      if (!blob) throw new Error('the page could not be encoded');
      return blob;
    };
    try {
      const png = await encode('image/png');
      let best = png;
      if (png.size > Math.min(PNG_ENOUGH, bytes)) {
        for (const quality of JPEG_QUALITIES) {
          const jpeg = await encode('image/jpeg', quality);
          if (png.size <= bytes && jpeg.size * 2 > png.size) break;
          if (jpeg.size < best.size) best = jpeg;
          if (best.size <= bytes) break;
        }
      }
      return new Uint8Array(await best.arrayBuffer());
    } finally {
      canvas.width = 0;
      canvas.height = 0;
    }
  }

  /** Frees pdf.js's memory for this PDF. */
  async close(): Promise<void> {
    if (this.#closed) return;
    this.#closed = true;
    try {
      await this.#task.destroy();
    } finally {
      openDocuments -= 1;
    }
  }
}
