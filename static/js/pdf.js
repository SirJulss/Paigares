// Imported PDFs (lecture slides, worksheets): pdf.js (Apache-2.0, vendored) renders them as page
// backgrounds and reads their text for the search. Loaded only when a notebook has PDF pages.
const BASE = new URL('../vendor/pdfjs/', import.meta.url).href;
let lib = null;
async function pdfjs() {
  if (!lib) {
    lib = await import('../vendor/pdfjs/pdf.min.mjs');
    lib.GlobalWorkerOptions.workerSrc = BASE + 'pdf.worker.min.mjs';
  }
  return lib;
}
const OPTS = { cMapUrl: BASE + 'cmaps/', cMapPacked: true, standardFontDataUrl: BASE + 'standard_fonts/', wasmUrl: BASE + 'wasm/', iccUrl: BASE + 'iccs/', isEvalSupported: false };

export async function openPdf(src) {
  const L = await pdfjs();
  return L.getDocument(typeof src === 'string' ? { url: src, ...OPTS } : { data: src, ...OPTS }).promise;
}

// pdf.js 6 closes a document through its loading task (the document itself has no destroy())
export function closePdf(doc) {
  try { (doc?.loadingTask || doc)?.destroy?.(); } catch { /* already closed */ }
}

const docs = new Map(); // url -> Promise<document>
export function docFor(url) {
  let d = docs.get(url);
  if (!d) {
    d = openPdf(url);
    d.catch(() => docs.delete(url));
    docs.set(url, d);
  }
  return d;
}

// Size (in points, as displayed: rotation applied) and the text lines of every page, in page units
// (the page is 1000 wide), for the search.
export async function pageInfos(doc, onProgress) {
  const out = [];
  for (let i = 1; i <= doc.numPages; i++) {
    const page = await doc.getPage(i);
    const vp = page.getViewport({ scale: 1 });
    const k = 1000 / vp.width;
    let lines = [];
    try {
      const tc = await page.getTextContent();
      let cur = null;
      for (const it of tc.items) {
        if (!('str' in it)) continue;
        const [x, y] = vp.convertToViewportPoint(it.transform[4], it.transform[5]);
        const h = Math.hypot(it.transform[2], it.transform[3]) || 10;
        const w = it.width || it.str.length * h * 0.5;
        if (it.str.trim()) {
          const bb = [x * k, (y - h) * k, (x + w) * k, y * k];
          if (cur && Math.abs(cur.bb[3] - bb[3]) < h * k * 0.6) {
            cur.t += (cur.t.endsWith(' ') || it.str.startsWith(' ') ? '' : ' ') + it.str;
            cur.bb = [Math.min(cur.bb[0], bb[0]), Math.min(cur.bb[1], bb[1]), Math.max(cur.bb[2], bb[2]), Math.max(cur.bb[3], bb[3])];
          } else {
            if (cur) lines.push(cur);
            cur = { t: it.str, bb };
          }
        }
        if (it.hasEOL && cur) { lines.push(cur); cur = null; }
      }
      if (cur) lines.push(cur);
    } catch { lines = []; }
    out.push({ w: Math.round(vp.width * 100) / 100, h: Math.round(vp.height * 100) / 100, lines: lines.map(l => ({ t: l.t.replace(/\s+/g, ' ').trim(), bb: l.bb.map(v => Math.round(v)) })).filter(l => l.t) });
    page.cleanup();
    onProgress?.(i, doc.numPages);
  }
  return out;
}

// One page as a canvas, pxWidth device pixels wide.
export async function renderPage(url, pageNo, pxWidth) {
  const doc = await docFor(url);
  const page = await doc.getPage(pageNo);
  const vp1 = page.getViewport({ scale: 1 });
  const vp = page.getViewport({ scale: pxWidth / vp1.width });
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(vp.width));
  canvas.height = Math.max(1, Math.round(vp.height));
  const c = canvas.getContext('2d', { alpha: false });
  c.fillStyle = '#fff';
  c.fillRect(0, 0, canvas.width, canvas.height);
  await page.render({ canvasContext: c, canvas, viewport: vp, background: '#ffffff' }).promise;
  return canvas;
}
