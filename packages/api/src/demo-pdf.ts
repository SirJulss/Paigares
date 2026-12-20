// Small PDFs for the MockBackend: a slide deck pdf.js can open, draw and read text from, and the
// broken and protected files the import's error states need (docs/screens/pdf-import.md,
// "States"). Written by hand, object by object, with a correct cross-reference table.

const encoder = new TextEncoder();

/** A PDF string literal: backslashes and parentheses escaped, Latin-1 only. */
function literal(text: string): string {
  return `(${text.replace(/[\\()]/g, (c) => `\\${c}`).replace(/[^\x20-\x7e]/g, '?')})`;
}

/** Joins numbered objects into a PDF with its xref table and trailer. */
function assemble(objects: string[], trailerExtra = ''): Uint8Array {
  let body = '%PDF-1.7\n%\xe2\xe3\xcf\xd3\n';
  const offsets: number[] = [];
  objects.forEach((object, i) => {
    // One byte per character: the file is written as Latin-1 below.
    offsets.push(body.length);
    body += `${i + 1} 0 obj\n${object}\nendobj\n`;
  });
  const xref = body.length;
  body += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) body += `${String(offset).padStart(10, '0')} 00000 n \n`;
  body += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R${trailerExtra} >>\nstartxref\n${xref}\n%%EOF\n`;
  // Latin-1 bytes, one per character, as PDF syntax is.
  const bytes = new Uint8Array(body.length);
  for (let i = 0; i < body.length; i++) bytes[i] = body.charCodeAt(i) & 0xff;
  return bytes;
}

/** Options of {@link slidePdf}. */
export interface SlideOptions {
  /** The deck's title on every slide; "Endliche Automaten" by default. */
  title?: string;
  /** Text on the slides; `false` draws only shapes (a scan without text). */
  text?: boolean;
  /** Page size in points; 960 × 540 (16:9) by default. */
  size?: { w: number; h: number };
  /**
   * Bytes of an unused filler object between each page and its content, so pdf.js has to read
   * a range of its own for every page's text (the mock's slow deck shows the progress card page
   * by page).
   */
  pad?: number;
}

/**
 * A slide deck of `pages` pages: a coloured band at the top, the title and two lines of text in
 * Helvetica, and a few shapes, so pdf.js has something to draw and something to extract.
 */
export function slidePdf(pages: number, options: SlideOptions = {}): Uint8Array {
  const { w, h } = options.size ?? { w: 960, h: 540 };
  const title = options.title ?? 'Endliche Automaten';
  const text = options.text ?? true;
  const pad = options.pad ?? 0;
  const per = pad > 0 ? 3 : 2;
  const objects: string[] = [];
  // 1 catalog, 2 page tree, 3 font; then per page its page object, a filler where asked for, and
  // its content stream.
  const kids = Array.from({ length: pages }, (_, i) => `${4 + i * per} 0 R`).join(' ');
  objects.push('<< /Type /Catalog /Pages 2 0 R >>');
  objects.push(`<< /Type /Pages /Kids [${kids}] /Count ${pages} >>`);
  objects.push('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>');
  for (let i = 0; i < pages; i++) {
    const n = i + 1;
    const lines = [
      `q 0.94 0.95 0.97 rg 0 0 ${w} ${h} re f Q`,
      `q 0.18 0.44 0.42 rg 0 ${h - 36} ${w} 36 re f Q`,
      `q 0.18 0.44 0.42 RG 3 w ${w * 0.55} ${h * 0.18} ${w * 0.35} ${h * 0.4} re S Q`,
      `q 0.75 0.2 0.2 rg ${w * 0.6} ${h * 0.25} 40 40 re f Q`,
    ];
    if (text) {
      lines.push(
        `BT /F1 30 Tf 0.1 0.1 0.12 rg 48 ${h - 100} Td ${literal(`${title} ${n}`)} Tj ET`,
        `BT /F1 20 Tf 0.2 0.2 0.24 rg 48 ${h - 170} Td ${literal('Ein DFA ist ein 5-Tupel')} Tj 0 -34 Td ${literal(`Zustandsmenge und Alphabet, Folie ${n}`)} Tj ET`,
      );
    }
    const stream = lines.join('\n');
    // The page, then the filler, then its content: drawing or reading the text of a page needs
    // a range of its own.
    objects.push(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${w} ${h}] /Resources << /Font << /F1 3 0 R >> >> /Contents ${4 + i * per + per - 1} 0 R >>`,
    );
    if (pad > 0) objects.push(`<< /Length ${pad} >>\nstream\n${' '.repeat(pad)}\nendstream`);
    objects.push(`<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`);
  }
  return assemble(objects);
}

/**
 * A PDF protected with a user password: pdf.js cannot open it without one and asks for it
 * (`PasswordException`). The security handler's hashes match no password.
 */
export function encryptedPdf(): Uint8Array {
  const hex = (seed: number) =>
    Array.from({ length: 32 }, (_, i) =>
      ((seed * 31 + i * 17) & 0xff).toString(16).padStart(2, '0'),
    ).join('');
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] >>',
    `<< /Filter /Standard /V 1 /R 2 /O <${hex(7)}> /U <${hex(11)}> /P -44 >>`,
  ];
  return assemble(
    objects,
    ` /Encrypt 4 0 R /ID [<${hex(3).slice(0, 32)}> <${hex(3).slice(0, 32)}>]`,
  );
}

/** A file that starts like a PDF and is not one: pdf.js reports it invalid. */
export function brokenPdf(): Uint8Array {
  return encoder.encode('%PDF-1.7\nthis file ends before its first object\n');
}
