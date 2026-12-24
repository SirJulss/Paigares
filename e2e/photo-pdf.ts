// A PDF with a photo, for the tests of the exports in the browser and in the real app.

import { deflateSync } from 'node:zlib';

/**
 * Two slides with the teal band of the demo slides: one with nothing else, and one with a picture
 * full of grain below it, as in a photo or a scan.
 */
export function photoPdf(): Uint8Array {
  const [w, h] = [480, 240];
  let seed = 1;
  const grain = Buffer.alloc(w * h * 3).map(() => {
    seed = (seed * 48271) % 0x7fffffff;
    return seed & 0xff;
  });
  const image = deflateSync(grain);
  const band = 'q 0.18 0.44 0.42 rg 0 504 960 36 re f Q';
  const page = (content: number) =>
    `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] /Resources << /XObject << /Im1 7 0 R >> >> /Contents ${content} 0 R >>`;
  const stream = (text: string) => `<< /Length ${text.length} >>\nstream\n${text}\nendstream`;
  return pdfOf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>',
    page(5),
    page(6),
    stream(band),
    stream(`q 960 0 0 480 0 0 cm /Im1 Do Q ${band}`),
    `<< /Type /XObject /Subtype /Image /Width ${w} /Height ${h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate true /Filter /FlateDecode /Length ${image.length} >>\nstream\n${image.toString('latin1')}\nendstream`,
  ]);
}

/** A PDF file of these objects, numbered from 1; the first is the catalog. */
export function pdfOf(objects: string[]): Uint8Array {
  let body = '%PDF-1.7\n';
  const offsets = objects.map((object, i) => {
    const at = body.length;
    body += `${i + 1} 0 obj\n${object}\nendobj\n`;
    return at;
  });
  const xref = body.length;
  body += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const at of offsets) body += `${String(at).padStart(10, '0')} 00000 n \n`;
  body += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(body, 'latin1');
}
