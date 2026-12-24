// Writes the files pdf.js needs besides its own code to packages/ink/pdf-data/, each as an ES module
// that holds its bytes (byte-module.mjs): `src/pdf/data.ts` hands them to pdf.js, because the
// page may not `fetch` them (ADR-0050).
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { byteModule } from './byte-module.mjs';

const FILES = [
  'wasm/openjpeg.wasm',
  'wasm/jbig2.wasm',
  'standard_fonts/FoxitSymbol.pfb',
  'standard_fonts/FoxitDingbats.pfb',
];

/** What a decoder may hold in memory at most, in pages of 64 KiB: 512 MiB. */
const MEMORY_MAX = 8192;

const pdfjs = dirname(createRequire(import.meta.url).resolve('pdfjs-dist/package.json'));
const out = join(dirname(fileURLToPath(import.meta.url)), '..', 'pdf-data');
mkdirSync(out, { recursive: true });
for (const file of FILES) {
  const decoder = file.endsWith('.wasm');
  const original = readFileSync(join(pdfjs, file));
  const bytes = decoder ? limitMemory(original) : original;
  const from = `pdfjs-dist/${file}${decoder ? ' (changed: a lower memory maximum)' : ''}`;
  writeFileSync(
    join(out, `${basename(file)}.js`),
    byteModule(bytes, `scripts/build-pdf-data.mjs from ${from}`),
    'utf8',
  );
  console.log(`build-pdf-data: ${basename(file)}.js (${bytes.length} bytes)`);
}

/**
 * The module with {@link MEMORY_MAX} as the maximum of its memory. pdf.js's decoders may grow to
 * 2 GiB, which a file of a few KB can make them do, and a window on a tablet ends there. The
 * largest honest picture takes 268 MB (`PDF_IMAGE_AREA` in src/pdf/pdf.ts, four colours of four
 * bytes each). A decoder that wants more fails, and only its picture stays out.
 */
function limitMemory(wasm) {
  // After the eight bytes of the header: sections of an id, a size and that many bytes.
  for (let at = 8; at < wasm.length;) {
    const size = leb(wasm, at + 1);
    if (wasm[at] !== 5) {
      at = size.end + size.value;
      continue;
    }
    // One memory: a count of 1, the flag "has a maximum", the minimum and the maximum.
    const min = leb(wasm, size.end + 2);
    const max = leb(wasm, min.end);
    if (wasm[size.end] !== 1 || wasm[size.end + 1] !== 1 || max.end !== size.end + size.value)
      break;
    if (min.value > MEMORY_MAX || max.value < MEMORY_MAX) break;
    const memory = [1, 1, ...toLeb(min.value), ...toLeb(MEMORY_MAX)];
    return Buffer.concat([
      wasm.subarray(0, at + 1),
      Buffer.from([...toLeb(memory.length), ...memory]),
      wasm.subarray(max.end),
    ]);
  }
  throw new Error('build-pdf-data: a decoder of pdf.js has another memory than expected');
}

/** The LEB128 number at `at` and where it ends. */
function leb(data, at) {
  let value = 0;
  for (let shift = 0; ; shift += 7) {
    const byte = data[at++];
    value += (byte & 0x7f) * 2 ** shift;
    if (byte < 0x80) return { value, end: at };
  }
}

function toLeb(value) {
  const bytes = [];
  do {
    bytes.push((value & 0x7f) | (value > 0x7f ? 0x80 : 0));
    value >>>= 7;
  } while (value > 0);
  return bytes;
}
