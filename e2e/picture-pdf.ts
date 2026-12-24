// PDFs with the pictures and fonts pdf.js needs files of its own for (issue 88), for the tests in
// the browser: JPEG 2000, JBIG2 and CCITT fax pictures, and text in standard fonts the file does
// not bring. Made here by hand; nothing in them is from another document.

import { pdfOf } from './photo-pdf';

/** 16 × 16 pixels in four squares: red, green, blue, yellow. A JP2 file, without loss (OpenJPEG). */
const JPX = Buffer.from(
  'AAAADGpQICANCocKAAAAFGZ0eXBqcDIgAAAAAGpwMiAAAAAtanAyaAAAABZpaGRyAAAAEAAAABAAAwcHAAAAAAAPY29s' +
    'cgEAAAAAABAAAAHbanAyY/9P/1EALwAAAAAAEAAAABAAAAAAAAAAAAAAABAAAAAQAAAAAAAAAAAAAwcBAQcBAQcBAf9S' +
    'AAwAAAABAAQEBAAB/1wAEEBASEhQSEhQSEhQSEhQ/2QAJQABQ3JlYXRlZCBieSBPcGVuSlBFRyB2ZXJzaW9uIDIuNS40' +
    '/5AACgAAAAABVwAB/5PD5wIEz7QEB8fUBAlvx9oFH2gU/MCABWcFzwLzx9oFD6gKB84IAWcC3wK/wPkAx9oFH4AQCQGP' +
    'BsvPwBp+AND7QUAE8GaFrYcExQnLcIcELt3tG8faCwfOEgHwhgxRfHoPBkI+kQQwHcPqBY+0Gg+oFAnZhRtXB3Jp/ll/' +
    'BuAh9p/H2hU/ALh9oQAXxDmoWo1QING/FqguQPccbG+CdeEWrlAwbcEEX8faEw+oJgHwhhhzN9T8s17+ICAu0cvwUlNm' +
    '7xatWMfaEx9oTB9QMBnlHQtx21JDfwxmsATVAXuLphYBuogCa8faFx9oXD7QQCIZN/NjJ/pqc3K/A3wHneVREePt+O8k' +
    'K2NPx9oVB84mAfCGSnV96tbnhbKCQwDUxI5PjMX/fyQsL8faFR9oVB9QIEsgWZ/an9LQwwIAytKIYEoc0CAfJN1Rc//Z',
  'base64',
);

/** 16 × 16 pixels, the left half black, in CCITT Group 4. */
const FAX = Buffer.from('26a2fffffffffffe002002', 'hex');

const u32 = (...values: number[]) =>
  Buffer.concat(
    values.map((value) => {
      const bytes = Buffer.alloc(4);
      bytes.writeUInt32BE(value);
      return bytes;
    }),
  );

/** One segment of a JBIG2 stream (T.88, 7.2), of page 1 and referring to no other. */
const segment = (number: number, type: number, data: Buffer) =>
  Buffer.concat([u32(number), Buffer.from([type, 0, 1]), u32(data.length), data]);
const pageInfo = segment(0, 48, Buffer.concat([u32(16, 16, 0, 0), Buffer.from([0, 0, 0])]));
/** A region of `side` × `side` pixels at the page's corner, coded as in a Group 4 fax (MMR). */
const region = (number: number, type: number, side: number) =>
  segment(number, type, Buffer.concat([u32(side, side, 0, 0), Buffer.from([0, 1]), FAX]));

/** The picture of {@link FAX} as JBIG2: page information and an immediate region. */
const JBIG2 = Buffer.concat([pageInfo, region(1, 38, 16)]);
/** 16 × 16 pixels too, which ask the decoder for 3 GB: twelve auxiliary regions of 264 MB. */
const JBIG2_HUNGRY = Buffer.concat([
  pageInfo,
  ...Array.from({ length: 12 }, (_, i) => region(i + 1, 36, 46_000)),
]);
/** The same JPEG 2000 file with everything after the size of its picture made up. */
const JPX_BROKEN = Buffer.from(JPX.map((byte, i) => (i < 120 ? byte : (i * 37) & 0xff)));

const picture = (filter: string, data: Buffer, more: string) =>
  `<< /Type /XObject /Subtype /Image /Width 16 /Height 16 ${more} /Filter /${filter} /Length ${data.length} >>\nstream\n${data.toString('latin1')}\nendstream`;
const bilevel = '/ColorSpace /DeviceGray /BitsPerComponent 1';
const font = (name: string) => `<< /Type /Font /Subtype /Type1 /BaseFont /${name} >>`;

/** What the slides draw, by the name their content uses. */
const XOBJECTS = {
  Jpx: picture('JPXDecode', JPX, ''),
  JpxBroken: picture('JPXDecode', JPX_BROKEN, ''),
  Jbig2: picture('JBIG2Decode', JBIG2, bilevel),
  Jbig2Mask: picture('JBIG2Decode', JBIG2, '/ImageMask true /BitsPerComponent 1'),
  Jbig2Broken: picture('JBIG2Decode', JBIG2.subarray(0, 40), bilevel),
  Jbig2Hungry: picture('JBIG2Decode', JBIG2_HUNGRY, bilevel),
  Fax: picture('CCITTFaxDecode', FAX, `${bilevel} /DecodeParms << /K -1 /Columns 16 /Rows 16 >>`),
};
const FONTS = {
  Dingbats: font('ZapfDingbats'),
  Symbol: font('Symbol'),
  Helvetica: font('Helvetica'),
};

const BAND = 'q 0.18 0.44 0.42 rg 0 504 960 36 re f Q';
/** Draws one of the pictures `side` points wide, its top left corner at (x, y) from the top left. */
const draw = (name: keyof typeof XOBJECTS, x: number, y: number, side: number) =>
  `q ${side} 0 0 ${side} ${x} ${540 - y - side} cm /${name} Do Q`;
/** Text in one of the fonts, its baseline `y` points below the top. */
const text = (name: keyof typeof FONTS, size: number, x: number, y: number, string: string) =>
  `BT /${name} ${size} Tf ${x} ${540 - y} Td (${string}) Tj ET`;

const SLIDES = {
  jpx: [draw('Jpx', 40, 80, 400)],
  bilevel: [
    draw('Jbig2', 40, 200, 200),
    `1 0 0 rg ${draw('Jbig2Mask', 280, 200, 200)}`,
    draw('Fax', 520, 200, 200),
  ],
  /** A filled square, a sum sign, and a line of text. */
  symbols: [
    text('Dingbats', 400, 40, 440, 'n'),
    text('Symbol', 400, 500, 390, '\\345'),
    text('Helvetica', 24, 40, 500, 'Folie 1'),
  ],
  /** Three pictures that cannot be decoded, then two that can. */
  broken: [
    draw('JpxBroken', 40, 80, 200),
    draw('Jbig2Broken', 280, 80, 200),
    draw('Jbig2Hungry', 520, 80, 200),
    draw('Jpx', 40, 320, 200),
    draw('Jbig2', 280, 320, 200),
  ],
};
export type Slide = keyof typeof SLIDES;

/** A PDF of these slides, 960 × 540 points each, with the teal band of the demo slides on top. */
export function picturePdf(...slides: Slide[]): Uint8Array {
  const first = 3 + 2 * slides.length;
  const names = (objects: object, from: number) =>
    Object.keys(objects)
      .map((name, i) => `/${name} ${from + i} 0 R`)
      .join(' ');
  const resources =
    `<< /XObject << ${names(XOBJECTS, first)} >> ` +
    `/Font << ${names(FONTS, first + Object.keys(XOBJECTS).length)} >> >>`;
  const pages = slides.flatMap((slide, i) => {
    const content = [BAND, ...SLIDES[slide]].join('\n');
    return [
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] /Resources ${resources} /Contents ${4 + 2 * i} 0 R >>`,
      `<< /Length ${content.length} >>\nstream\n${content}\nendstream`,
    ];
  });
  const kids = slides.map((_, i) => `${3 + 2 * i} 0 R`).join(' ');
  return pdfOf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    `<< /Type /Pages /Kids [${kids}] /Count ${slides.length} >>`,
    ...pages,
    ...Object.values(XOBJECTS),
    ...Object.values(FONTS),
  ]);
}
