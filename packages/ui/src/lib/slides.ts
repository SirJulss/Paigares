// The editor's slides (docs/screens/pdf-import.md): the pictures under the ink of pages with a
// PDF background. The ink engine asks for a page's picture in its idle time; this module opens
// the PDF through `blob.read` (in ranges, never a path) and lets pdf.js draw the page. A few
// PDFs stay open while the editor shows their pages. The slides of an export are drawn here too
// (docs/screens/export.md), one PDF open at a time.

import { LIMITS, type Backend, type Hash, type PageBackground } from '@paigares/api';
import { PdfDocument, PdfOpenError, type BackdropSource, type PdfSource } from '@paigares/ink';
import { app } from './app.svelte';
import { drawGuard } from './draw-guard';
import type { SlideRenderer } from './export-slides';

/** PDFs kept open at once: a lecture usually shows one deck, rarely two. */
const OPEN_MAX = 3;

/** The engine's key of a background: the PDF and its page. */
export function backdropKey(bg: PageBackground): string {
  return `${bg.blob}#${bg.page}`;
}

/**
 * A stored PDF as pdf.js reads it: its size, its first bytes, and ranges on demand. `ready` is
 * awaited before every call to the core (the editor's pen gate).
 */
export async function blobSource(
  blob: Hash,
  core: Backend = app.core,
  ready?: () => Promise<void>,
): Promise<PdfSource> {
  const read = async (offset: number, len: number) => {
    await ready?.();
    return core.call('blob.read', { blob, offset, len: Math.min(len, LIMITS.blobReadMax) });
  };
  const head = await read(0, LIMITS.blobReadMax);
  if (head.length < LIMITS.blobReadMax) return { size: head.length, initial: head, read };
  // A larger file: its end, from one-byte reads (doubling, then halving). Byte `lo - 1`
  // exists, byte `hi - 1` does not.
  let lo = head.length;
  let hi = lo * 2;
  while ((await read(hi - 1, 1)).length === 1) {
    lo = hi;
    hi *= 2;
  }
  while (hi - lo > 1) {
    const mid = Math.floor((lo + hi) / 2);
    if ((await read(mid - 1, 1)).length === 1) lo = mid;
    else hi = mid;
  }
  return { size: lo, initial: head, read };
}

/**
 * Why the file of a slide is not on this device, as `blob.read` says it: on its way from the
 * home server, not on the home server either, or simply not here (no home server in reach).
 */
export type SlideWait = 'fetching' | 'not_on_server' | 'missing';

/** The reason in a failed read of a PDF, if the failure is a file that is not here. */
export function slideWait(error: unknown): SlideWait | undefined {
  for (let e = error, depth = 0; e instanceof Error && depth < 4; e = e.cause, depth += 1) {
    const key = (e as { msgKey?: unknown }).msgKey;
    if (key === 'error.blob_on_its_way') return 'fetching';
    if (key === 'error.blob_not_on_server') return 'not_on_server';
    if (key === 'error.blob_not_found') return 'missing';
  }
  return undefined;
}

/** A slide pdf.js fails to draw this often in a row is taken as one it cannot draw. */
const DRAW_TRIES = 3;

/** A slide that can never be drawn: the engine leaves the page's paper and does not ask again. */
class SlideGone extends Error {
  readonly permanent = true;

  constructor(cause: unknown) {
    super('the slide cannot be drawn');
    this.name = 'SlideGone';
    this.cause = cause;
  }
}

/**
 * The pictures of one screen; `close` frees every PDF it opened.
 *
 * A PDF that is not on this device (it comes from the home server) is no failure of the file:
 * `waiting` hears why, the engine keeps asking, and the slide is drawn once the file is here.
 *
 * `penUp` resolves while no pen is down, at once or at the lift (the window's pen gate). Every
 * read of a PDF's bytes waits for it, and so does pdf.js where it draws on the main thread: a
 * slide that began to draw before the pen came down calls the core again only after the lift
 * (review of PR 100, finding 8: ten `blob.read` calls during one stroke), and then arrives.
 */
export function slidePictures(
  penUp: () => Promise<void> = () => app.pen.up(),
  core?: Backend,
  /** Told when a PDF turns out not to be on this device, and when it opened after all. */
  waiting?: (blob: Hash, why: SlideWait | undefined) => void,
): {
  source: BackdropSource;
  close(): void;
} {
  const open = new Map<string, Promise<PdfDocument>>();
  /** How often in a row pdf.js failed to draw a slide. */
  const drawFailed = new Map<string, number>();
  let closed = false;

  const documentOf = (blob: string): Promise<PdfDocument> => {
    let doc = open.get(blob);
    if (doc) {
      // Most recently used last.
      open.delete(blob);
      open.set(blob, doc);
      return doc;
    }
    // The app's core, asked for when the first PDF opens: this may be made before it connects.
    doc = blobSource(blob, core ?? app.core, penUp).then((source) =>
      PdfDocument.open(source, { ready: penUp }),
    );
    open.set(blob, doc);
    doc.catch(() => open.delete(blob));
    while (open.size > OPEN_MAX) {
      const [oldest, gone] = open.entries().next().value ?? [];
      if (oldest === undefined || !gone) break;
      open.delete(oldest);
      void gone.then((d) => d.close()).catch(() => {});
    }
    return doc;
  };

  const source: BackdropSource = async (key, width, signal) => {
    if (closed) throw new Error('the editor closed');
    const at = key.lastIndexOf('#');
    const blob = key.slice(0, at);
    const page = Number(key.slice(at + 1));
    const opening = documentOf(blob);
    /** The document saw a failed read and is of no use any more: the next try opens it afresh. */
    const forget = () => {
      if (open.get(blob) === opening) open.delete(blob);
      void opening.then((d) => d.close()).catch(() => {});
    };
    let doc: PdfDocument;
    try {
      doc = await opening;
      waiting?.(blob, undefined);
    } catch (error) {
      // The file is not on this device (yet): the page says so, and the engine asks again.
      const why = slideWait(error);
      if (why) waiting?.(blob, why);
      // The file itself is at fault: asking again cannot help. Anything else may pass (the
      // core was busy): the engine asks again.
      if (error instanceof PdfOpenError && error.permanent) throw new SlideGone(error);
      throw error;
    }
    if (!drawGuard.begin(key)) throw new SlideGone(new Error('drawing it ended the window'));
    try {
      const picture = await doc.render(page, width, signal);
      drawFailed.delete(key);
      return picture;
    } catch (error) {
      if (signal.aborted || closed) throw error;
      if (error instanceof PdfOpenError) {
        // A read of the file failed while the page was drawn.
        forget();
        throw error;
      }
      // pdf.js could not draw the page. That may be the page, for good, or something that
      // passes (its worker went away with another PDF): a few tries tell.
      const failures = (drawFailed.get(key) ?? 0) + 1;
      drawFailed.set(key, failures);
      if (failures >= DRAW_TRIES) throw new SlideGone(error);
      throw error;
    } finally {
      drawGuard.end(key);
    }
  };

  return {
    source,
    close() {
      closed = true;
      for (const doc of open.values()) void doc.then((d) => d.close()).catch(() => {});
      open.clear();
    },
  };
}

/**
 * Draws the slides of one export (`lib/export-slides.ts`): a page of a stored PDF as a PNG or
 * JPEG, as wide as asked for. One PDF is open at a time, for as long as the slides come from it. The pen
 * gate holds as for the editor's slides, and so does the guard: a slide whose drawing ended the
 * window is left out, here and there, and the export shows its frame.
 */
export function exportSlides(
  penUp: () => Promise<void> = () => app.pen.up(),
  core?: Backend,
): SlideRenderer {
  let open: { blob: Hash; doc: Promise<PdfDocument>; over: AbortController } | undefined;

  const close = async (): Promise<void> => {
    const gone = open;
    open = undefined;
    gone?.over.abort(new Error('the export needs this PDF no more'));
    await gone?.doc.then((d) => d.close()).catch(() => {});
  };

  const documentOf = async (blob: Hash): Promise<PdfDocument> => {
    if (open?.blob !== blob) {
      await close();
      const over = new AbortController();
      // Nothing is read for a PDF nobody needs any more, also when the pen held the read back.
      const ready = async () => {
        await penUp();
        over.signal.throwIfAborted();
      };
      const doc = blobSource(blob, core ?? app.core, ready).then((source) =>
        PdfDocument.open(source, { ready, signal: over.signal }),
      );
      const mine = { blob, doc, over };
      open = mine;
      // A read that failed may pass: the next slide opens the PDF afresh. A file that is broken
      // itself stays, so it is not read again for every slide.
      doc.catch((error: unknown) => {
        if (open === mine && !(error instanceof PdfOpenError && error.permanent)) open = undefined;
      });
    }
    return open.doc;
  };

  return {
    ready: () => PdfDocument.prepare(),
    async render(blob, page, width, signal, bytes) {
      const doc = await documentOf(blob);
      signal.throwIfAborted();
      const key = `${blob}#${page}`;
      if (!drawGuard.begin(key)) return undefined;
      try {
        const { w } = await doc.pageSize(page);
        return await doc.renderPagePicture(page, (width / w) * 72, bytes, signal);
      } catch (error) {
        // The document saw a failed read and answers nothing any more.
        if (error instanceof PdfOpenError) await close();
        throw error;
      } finally {
        drawGuard.end(key);
      }
    },
    close,
  };
}
