// The editor's slides (docs/screens/pdf-import.md): the pictures under the ink of pages with a
// PDF background. The ink engine asks for a page's picture in its idle time; this module opens
// the PDF through `blob.read` (in ranges, never a path) and lets pdf.js draw the page. A few
// PDFs stay open while the editor shows their pages.

import { LIMITS, type Backend, type Hash, type PageBackground } from '@paigares/api';
import { PdfDocument, type BackdropSource, type PdfSource } from '@paigares/ink';
import { app } from './app.svelte';

/** PDFs kept open at once: a lecture usually shows one deck, rarely two. */
const OPEN_MAX = 3;

/** The engine's key of a background: the PDF and its page. */
export function backdropKey(bg: PageBackground): string {
  return `${bg.blob}#${bg.page}`;
}

/** A stored PDF as pdf.js reads it: its size, its first bytes, and ranges on demand. */
export async function blobSource(blob: Hash, core: Backend = app.core): Promise<PdfSource> {
  const read = (offset: number, len: number) =>
    core.call('blob.read', { blob, offset, len: Math.min(len, LIMITS.blobReadMax) });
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

/** The pictures of one editor; `close` frees every PDF it opened. */
export function slidePictures(): { source: BackdropSource; close(): void } {
  const open = new Map<string, Promise<PdfDocument>>();
  let closed = false;

  const documentOf = (blob: string): Promise<PdfDocument> => {
    let doc = open.get(blob);
    if (doc) {
      // Most recently used last.
      open.delete(blob);
      open.set(blob, doc);
      return doc;
    }
    doc = blobSource(blob).then((source) => PdfDocument.open(source));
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
    const doc = await documentOf(blob);
    return doc.render(page, width, signal);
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
