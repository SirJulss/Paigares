// What pdf.js gets when it asks the page for one of its own files (issue 88): the bytes of the
// package, and decoders that cannot take the window's memory.

import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { describe, expect, it } from 'vitest';
import { PdfData } from './data';

/** A file of the npm package. */
const original = (file: string): Uint8Array =>
  new Uint8Array(readFileSync(createRequire(import.meta.url).resolve(`pdfjs-dist/${file}`)));

/** Starts a decoder with stand-ins for what pdf.js gives it, and returns its memory. */
async function memoryOf(filename: string): Promise<WebAssembly.Memory> {
  const module = await WebAssembly.compile(
    await new PdfData().fetch({ kind: 'wasmUrl', filename }),
  );
  const imports: Record<string, Record<string, () => number>> = {};
  for (const { module: from, name } of WebAssembly.Module.imports(module)) {
    (imports[from] ??= {})[name] = () => 0;
  }
  const { exports } = await WebAssembly.instantiate(module, imports);
  const memory = Object.values(exports).find((e) => e instanceof WebAssembly.Memory);
  if (!memory) throw new Error(`${filename} exports no memory`);
  return memory;
}

describe('PdfData', () => {
  it.each(['FoxitSymbol.pfb', 'FoxitDingbats.pfb'])('has the font %s', async (filename) => {
    const bytes = await new PdfData().fetch({ kind: 'standardFontDataUrl', filename });
    expect(Buffer.compare(bytes, original(`standard_fonts/${filename}`))).toBe(0);
  });

  it.each(['openjpeg.wasm', 'jbig2.wasm'])(
    'has the decoder %s, which stops at 512 MiB',
    async (filename) => {
      const memory = await memoryOf(filename);
      const pages = (mib: number) => mib * 16 - memory.buffer.byteLength / 65_536;
      // pdf.js lets it grow to 2 GiB.
      expect(() => memory.grow(pages(512) + 1)).toThrow(RangeError);
      expect(() => memory.grow(pages(512))).not.toThrow();
    },
  );

  it.each([
    // In the package under the GPL; a slide shows a font of the system.
    ['standardFontDataUrl', 'LiberationSans-Regular.ttf'],
    ['cMapUrl', 'UniGB-UCS2-H.bcmap'],
    ['wasmUrl', 'FoxitSymbol.pfb'],
    ['wasmUrl', '../openjpeg.wasm'],
    ['constructor', 'name'],
  ])('refuses %s %s', async (kind, filename) => {
    await expect(new PdfData().fetch({ kind, filename })).rejects.toThrow('is not in the app');
  });
});
