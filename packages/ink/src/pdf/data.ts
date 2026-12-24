// The files pdf.js needs besides its own code, for some PDFs only: the decoders of JPEG 2000,
// JBIG2 and CCITT fax pictures (Acrobat's small PDFs, scans) and the two standard fonts no
// system has under their names. pdf.js would `fetch` them, which the app's CSP refuses (no
// `connect-src 'self'`), so its worker asks the page, and the page answers with the bytes from a
// script of its own (ADR-0050). Each is a chunk of its own, loaded when a PDF asks for it.

import { textBytes } from '../text-bytes';

/**
 * By pdf.js's name for the folder and the file. Not here: Liberation Sans, for a PDF that names
 * Helvetica without bringing it (the package's copy is under the GPL, and pdf.js uses the
 * system's fonts first), and the character maps for Asian text without its own.
 */
const FILES = new Map<string, () => Promise<{ default: string }>>([
  ['wasmUrl/openjpeg.wasm', () => import('../../pdf-data/openjpeg.wasm.js')],
  ['wasmUrl/jbig2.wasm', () => import('../../pdf-data/jbig2.wasm.js')],
  ['standardFontDataUrl/FoxitSymbol.pfb', () => import('../../pdf-data/FoxitSymbol.pfb.js')],
  ['standardFontDataUrl/FoxitDingbats.pfb', () => import('../../pdf-data/FoxitDingbats.pfb.js')],
]);

/** What pdf.js calls for such a file (`getDocument`, `BinaryDataFactory`). */
export class PdfData {
  /**
   * The bytes of a file. Fails for one the app does not bring; pdf.js then goes on without it: the
   * picture stays out, or the text comes in a font of the system.
   */
  async fetch(file: { kind: string; filename: string }): Promise<Uint8Array<ArrayBuffer>> {
    const load = FILES.get(`${file.kind}/${file.filename}`);
    if (!load) throw new Error(`${file.filename} is not in the app`);
    return textBytes((await load()).default);
  }
}
