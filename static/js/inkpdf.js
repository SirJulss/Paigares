// Notebook pages as a printable vector PDF: the pen strokes, the paper pattern, and imported PDF pages
// underneath, drawn by the same rules as ink.js draws them on screen (always the light-paper look).
//
// Needs pdf-lib 1.17 (static/vendor/pdf-lib, MIT), passed in as its namespace: window.PDFLib in the
// browser after loading vendor/pdf-lib/pdf-lib.min.js, require() of the same file in node.
//
//   const bytes = await inkPdf(window.PDFLib, pages, { loadFile: name => fetch(...).then(r => r.arrayBuffer()) });
//
// Geometry: page units become points with k = 595.2756 / 1000, so a page is A4 wide.
//   'a4'      one A4 page; what is outside is cut off.
//   endless   as wide as the content (at least 1000 units, scaled down to fit A4 if wider), cut into
//             A4-high slices; a stroke is drawn on every slice it touches, the paper runs on.
//   bg        a page of an imported PDF, bg.w x bg.h points as pdf.js shows it (crop box, /Rotate);
//             the original page is embedded as a vector form underneath, the ink on top.
//
// When a PDF page cannot be embedded as vectors (encrypted, unreadable, missing, pdf-lib fails on it),
// opt.renderBg(bg) -> { bytes, type: 'png' | 'jpg' } supplies a picture of it instead, stretched to
// bg.w x bg.h. Without one, or if that fails too, the page keeps only its ink. One broken page never
// stops the export. What happened is listed on the result:
//   bytes.fallbacks = [{ file, page, reason, detail, image }]   (empty when every page is vector)
//   reason: 'no-loadFile' | 'load' | 'encrypted' | 'unreadable' | 'missing-page' | 'embed' | 'save'
//   image:  true = the picture from renderBg is underneath, false = no background

import { TOOLS, PAPER, PAGE_W, paperId, toolOf, widthAt, colorOf, alphaOf, boxOf, contentExtent } from './ink.js';

const A4_W_PT = 595.2756; // 210 mm
const A4_H_PT = 841.8898; // 297 mm
const MIN_W = 0.25; // thinnest line, pt
const WIDTH_STEP = 10; // pressure widths are rounded to 1/10 pt; a new path starts only where the width changes
const PAPER_LINE = 0.35; // pt
const PAPER_INK = { grid: '#e0e5ec', lined: '#d2d9e4', dotted: '#c3cad4', margin: '#efc1bf' }; // drawPaper, light paper
const FLAT = 0.05; // pt: a curve piece closer than this to a straight line is drawn as one
const CIRCLE = 0.5523; // control point distance of a Bézier quarter circle
const CHUNK = 8192; // operators per pushOperators call (spreading huge arrays overflows the stack)

const r2 = v => Math.round(v * 100) / 100; // coordinates to 1/100 pt

export async function inkPdf(PDFLib, pages, opt = {}) {
  // sources and pictures are fetched once per export, also if a second attempt is needed
  const ctx = { P: PDFLib, opt, files: new Map(), renders: new Map() };
  let why = null;
  for (const mode of ['vector', 'image', 'none']) {
    try {
      return await build(ctx, pages, mode, why);
    } catch (e) {
      // Should pdf-lib still fail while writing (it only gets here with pages it has read), try
      // again with pictures for the PDF pages, then without them.
      if (mode === 'none' || !pages.some(isBg)) throw e;
      why = failure('save', e);
    }
  }
}

async function build(ctx, pages, mode, why) {
  const { P, opt } = ctx;
  const { paper = true, title, author } = opt;
  const doc = await P.PDFDocument.create();
  if (title) doc.setTitle(String(title));
  if (author) doc.setAuthor(String(author));
  doc.setCreator('Paigares');
  doc.setProducer('Paigares (pdf-lib)');

  const { bgs, fallbacks } = await backgrounds(ctx, doc, pages, mode, why);
  const gstates = new Map(); // ExtGState refs, shared by all pages
  const sheet = (w, h, k, y0, strokes, under) => {
    const s = new Sheet(P, doc, doc.addPage([w, h]), gstates);
    s.op(P.pushGraphicsState(), P.rectangle(0, 0, w, h), P.clip(), P.endPath());
    under(s);
    drawStrokes(s, strokes, k, h + y0 * k);
    s.op(P.popGraphicsState());
    s.flush();
  };

  for (const page of pages) {
    const strokes = (page.strokes || []).filter(st => st && st.pts && st.pts.length);
    if (isBg(page)) {
      const { w, h } = page.bg;
      const bg = bgs.get(bgKey(page.bg));
      sheet(w, h, w / PAGE_W, 0, strokes, s => bg && s.background(bg, w, h));
    } else if (page.format === 'a4') {
      const k = A4_W_PT / PAGE_W;
      sheet(A4_W_PT, A4_H_PT, k, 0, strokes, s => paper && drawPaperPdf(s, page.paper, PAGE_W, 0, A4_H_PT / k, k, A4_H_PT));
    } else {
      const [mx, my] = contentExtent({ strokes });
      const W = Math.max(PAGE_W, (mx || 0) + 60); // || 0: a broken point must not lose the page
      const k = A4_W_PT / W;
      const sliceH = A4_H_PT / k;
      const n = Math.max(1, Math.ceil(my / sliceH) || 1);
      const slices = Array.from({ length: n }, () => []);
      for (const st of strokes) { // every slice the stroke touches, its width included
        const b = st.box || boxOf(st.pts);
        const hw = widthAt(st, 1);
        const a = Math.max(0, Math.floor((b[1] - hw) / sliceH)), z = Math.min(n - 1, Math.floor((b[3] + hw) / sliceH));
        for (let i = a; i <= z; i++) slices[i].push(st);
      }
      slices.forEach((list, i) => {
        const y0 = i * sliceH;
        sheet(A4_W_PT, A4_H_PT, k, y0, list, s => paper && drawPaperPdf(s, page.paper, W, y0, y0 + sliceH, k, A4_H_PT + y0 * k));
      });
    }
  }
  if (!doc.getPageCount()) doc.addPage([A4_W_PT, A4_H_PT]);
  const bytes = await doc.save({ objectsPerTick: 1000 });
  bytes.fallbacks = fallbacks;
  return bytes;
}

const isBg = page => !!(page.bg && page.bg.w > 0 && page.bg.h > 0);
const bgKey = bg => `${bg.file}\n${bg.page || 1}`;

// ------------------------------------------------------------------ operators of one output page

class Sheet {
  constructor(P, doc, page, gstates) {
    Object.assign(this, { P, doc, page, gstates, ops: [], gsNames: new Map(), group: null });
    this.reset();
  }
  reset() { this.sc = this.fc = this.lw = null; } // after Q the colours and the width are unknown again
  op(...ops) { for (const o of ops) this.ops.push(o); }
  flush() {
    for (let i = 0; i < this.ops.length; i += CHUNK) this.page.pushOperators(...this.ops.slice(i, i + CHUNK));
    this.ops = [];
  }
  strokeColor(hex) {
    if (hex === this.sc) return;
    this.ops.push(this.P.setStrokingRgbColor(...rgbOf(hex)));
    this.sc = hex;
  }
  fillColor(hex) {
    if (hex === this.fc) return;
    this.ops.push(this.P.setFillingRgbColor(...rgbOf(hex)));
    this.fc = hex;
  }
  width(w) {
    if (w === this.lw) return;
    this.ops.push(this.P.setLineWidth(w));
    this.lw = w;
  }
  // Opacity and blend mode: strokes that need them are drawn inside q /GSn gs ... Q.
  blend(alpha, multiply) {
    const key = alpha >= 1 && !multiply ? null : `${alpha}|${multiply ? 'M' : 'N'}`;
    if (key === this.group) return;
    const P = this.P;
    if (this.group) { this.ops.push(P.popGraphicsState()); this.reset(); }
    this.group = key;
    if (!key) return;
    let name = this.gsNames.get(key);
    if (!name) {
      let ref = this.gstates.get(key);
      if (!ref) {
        const ctx = this.doc.context;
        ref = ctx.register(ctx.obj({ Type: 'ExtGState', CA: alpha, ca: alpha, BM: multiply ? 'Multiply' : 'Normal' }));
        this.gstates.set(key, ref);
      }
      name = this.page.node.newExtGState('GS', ref);
      this.gsNames.set(key, name);
    }
    this.ops.push(P.pushGraphicsState(), P.setGraphicsState(name));
  }
  moveTo(x, y) { this.ops.push(this.P.moveTo(r2(x), r2(y))); }
  lineTo(x, y) { this.ops.push(this.P.lineTo(r2(x), r2(y))); }
  // A quadratic Bézier from (x0, y0) as the exact cubic (pdf-lib's appendQuadraticCurve is the 'v'
  // operator, which is not). Where the curve strays less than FLAT from its chord, a line does: with
  // dense pen samples that is most pieces, and it keeps the content stream (and its deflating) small.
  quad(x0, y0, qx, qy, x, y) {
    const dx = qx - (x0 + x) / 2, dy = qy - (y0 + y) / 2;
    if (dx * dx + dy * dy < 4 * FLAT * FLAT) return this.lineTo(x, y);
    this.ops.push(this.P.appendBezierCurve(r2(x0 + (2 / 3) * (qx - x0)), r2(y0 + (2 / 3) * (qy - y0)), r2(x + (2 / 3) * (qx - x)), r2(y + (2 / 3) * (qy - y)), r2(x), r2(y)));
  }
  dot(x, y, r) {
    const P = this.P, c = CIRCLE * r, B = (...a) => this.ops.push(P.appendBezierCurve(...a.map(r2)));
    this.moveTo(x + r, y);
    B(x + r, y + c, x + c, y + r, x, y + r);
    B(x - c, y + r, x - r, y + c, x - r, y);
    B(x - r, y - c, x - c, y - r, x, y - r);
    B(x + c, y - r, x + r, y - c, x + r, y);
    this.ops.push(P.closePath(), P.fill());
  }
  // the page of an imported PDF, or a picture of it, scaled to w x h
  background(bg, w, h) {
    const P = this.P;
    const name = this.page.node.newXObject('Bg', bg.ref);
    const sx = w / bg.w, sy = h / bg.h, m = bg.m;
    const cm = bg.image ? [w, 0, 0, h, 0, 0] : [sx * m[0], sy * m[1], sx * m[2], sy * m[3], sx * m[4], sy * m[5]];
    this.op(P.pushGraphicsState(), P.concatTransformationMatrix(...cm), P.drawObject(name), P.popGraphicsState());
  }
}

function rgbOf(hex) {
  let h = String(hex || '').replace('#', '');
  if (h.length === 3) h = h.replace(/./g, c => c + c);
  const v = /^[0-9a-f]{6}$/i.test(h) ? parseInt(h, 16) : 0x1d2433;
  return [((v >> 16) & 255) / 255, ((v >> 8) & 255) / 255, (v & 255) / 255].map(c => Math.round(c * 1000) / 1000);
}

// ------------------------------------------------------------------ strokes

// Highlighter first, the rest in order; page units (x, y) go to (x k, oy - y k).
function drawStrokes(s, strokes, k, oy) {
  const P = s.P;
  s.op(P.setLineCap(P.LineCapStyle.Round), P.setLineJoin(P.LineJoinStyle.Round));
  for (const st of strokes) if (toolOf(st) === 'marker') drawStroke(s, st, k, oy);
  for (const st of strokes) if (toolOf(st) !== 'marker') drawStroke(s, st, k, oy);
  s.blend(1, false);
}

// The same decisions as drawStroke in ink.js: a dot, one path of even width, or pieces of varying width.
function drawStroke(s, st, k, oy) {
  const P = s.P, pts = st.pts, n = pts.length;
  const tool = toolOf(st), t = TOOLS[tool];
  const col = colorOf(st, false), alpha = alphaOf(st, false);
  const wOf = p => Math.max(MIN_W, widthAt(st, p) * k);
  const X = p => p[0] * k, Y = p => oy - p[1] * k;
  s.blend(alpha, tool === 'marker');
  const b = st.box || boxOf(pts);
  if (n === 1 || (b[2] - b[0] < 0.8 && b[3] - b[1] < 0.8)) {
    s.fillColor(col);
    s.dot(X(pts[0]), Y(pts[0]), wOf(pts[0][2]) * 0.6);
    return;
  }
  s.strokeColor(col);
  let pmin = 1, pmax = 0;
  for (const p of pts) { const v = p[2] ?? 0.5; if (v < pmin) pmin = v; if (v > pmax) pmax = v; }
  if (t.gain === 0 || pmax - pmin < 0.12 || alpha < 1) { // one path: even width, and no overlaps for see-through ink
    s.width(r2(wOf((pmin + pmax) / 2)));
    let cx = X(pts[0]), cy = Y(pts[0]);
    s.moveTo(cx, cy);
    for (let i = 1; i < n - 1; i++) {
      const qx = X(pts[i]), qy = Y(pts[i]);
      const nx = (qx + X(pts[i + 1])) / 2, ny = (qy + Y(pts[i + 1])) / 2;
      s.quad(cx, cy, qx, qy, nx, ny);
      cx = nx; cy = ny;
    }
    s.lineTo(X(pts[n - 1]), Y(pts[n - 1]));
    s.op(P.stroke());
    return;
  }
  // each piece runs from one midpoint to the next with the width at its point; pieces of the same
  // (rounded) width are one path, round caps join them without a seam
  let mx = X(pts[0]), my = Y(pts[0]), open = false;
  for (let i = 1; i < n; i++) {
    const last = i === n - 1;
    const qx = X(pts[i]), qy = Y(pts[i]);
    const nx = last ? qx : (qx + X(pts[i + 1])) / 2, ny = last ? qy : (qy + Y(pts[i + 1])) / 2;
    const w = Math.max(MIN_W, Math.round(wOf(pts[i][2]) * WIDTH_STEP) / WIDTH_STEP);
    if (!open || w !== s.lw) {
      if (open) s.op(P.stroke());
      s.width(w);
      s.moveTo(mx, my);
      open = true;
    }
    s.quad(mx, my, qx, qy, nx, ny);
    mx = nx; my = ny;
  }
  if (open) s.op(P.stroke());
}

// ------------------------------------------------------------------ paper

// drawPaper of ink.js on light paper, for page units [y0, y1], page width w.
function drawPaperPdf(s, style, w, y0, y1, k, oy) {
  style = paperId(style, null);
  const step = PAPER[style];
  if (!step) return;
  const P = s.P, X = x => x * k, Y = y => oy - y * k;
  if (style === 'dotted') {
    const r = Math.max(0.5, 1.6 * k);
    s.fillColor(PAPER_INK.dotted);
    for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step) {
      for (let x = step; x < w; x += step) s.op(P.rectangle(r2(X(x) - r / 2), r2(Y(y) - r / 2), r2(r), r2(r)));
    }
    s.op(P.fill());
    return;
  }
  s.strokeColor(PAPER_INK[style]);
  s.width(PAPER_LINE);
  s.op(P.setLineCap(P.LineCapStyle.Butt));
  for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step) {
    s.moveTo(X(0), Y(y));
    s.lineTo(X(w), Y(y));
  }
  if (style === 'grid') {
    for (let x = step; x < w; x += step) {
      s.moveTo(X(x), Y(Math.max(0, y0)));
      s.lineTo(X(x), Y(y1));
    }
  }
  s.op(P.stroke());
  if (style === 'lined') { // the margin line
    s.strokeColor(PAPER_INK.margin);
    s.moveTo(X(100), Y(Math.max(0, y0)));
    s.lineTo(X(100), Y(y1));
    s.op(P.stroke());
  }
}

// ------------------------------------------------------------------ imported PDF pages

// Every page used as a background, embedded once: bgKey -> { ref, m, w, h } for a PDF page as a form
// XObject in its own user space, with m turning it into the page pdf.js shows (w x h points, origin
// bottom left); { image: true, ref } for a picture from renderBg; null for an empty page.
// mode 'vector' tries the PDF first, 'image' goes straight to pictures, 'none' leaves the ink alone.
async function backgrounds(ctx, doc, pages, mode, why) {
  const { P, opt } = ctx;
  const wanted = new Map(), bgs = new Map(), failed = new Map(), copiers = new Map();
  for (const page of pages) if (isBg(page) && !wanted.has(bgKey(page.bg))) wanted.set(bgKey(page.bg), page.bg);
  for (const [key, bg] of wanted) {
    if (mode !== 'vector') { failed.set(key, why); continue; }
    try {
      const src = await source(ctx, bg.file);
      // one copier per source, so that fonts and pictures shared by its pages are copied once
      if (!copiers.has(bg.file)) copiers.set(bg.file, P.PDFObjectCopier.for(src.context, doc.context));
      bgs.set(key, await embedPdfPage(P, doc, src, bg.page || 1, copiers.get(bg.file)));
    } catch (e) {
      failed.set(key, e);
    }
  }
  const fallbacks = [];
  for (const [key, err] of failed) {
    const bg = wanted.get(key);
    const entry = { file: bg.file, page: bg.page || 1, reason: err?.reason || 'embed', detail: String(err?.message || err), image: false };
    if (mode !== 'none' && opt.renderBg) {
      try {
        bgs.set(key, await embedPicture(P, doc, await rendered(ctx, key, bg)));
        entry.image = true;
      } catch (e) {
        entry.detail += ` / renderBg: ${e?.message || e}`;
      }
    }
    fallbacks.push(entry);
  }
  return { bgs, fallbacks };
}

const failure = (reason, e) => Object.assign(new Error(e?.message || String(e)), { reason });

function source(ctx, file) {
  if (!ctx.files.has(file)) ctx.files.set(file, loadSource(ctx, file));
  return ctx.files.get(file);
}
async function loadSource({ P, opt }, file) {
  if (!opt.loadFile) throw failure('no-loadFile', 'no loadFile');
  let bytes;
  try {
    bytes = await opt.loadFile(file);
  } catch (e) {
    throw failure('load', e);
  }
  try {
    const doc = await P.PDFDocument.load(bytes, { updateMetadata: false, parseSpeed: 1500 });
    doc.getPageCount(); // the parser is lenient: a file without a page tree fails here, not later
    return doc;
  } catch (e) {
    // EncryptedPDFError; neither its name nor instanceof survive pdf-lib's ES5 build
    throw failure(/\bis encrypted\b/.test(e?.message || '') ? 'encrypted' : 'unreadable', e);
  }
}

function rendered(ctx, key, bg) {
  if (!ctx.renders.has(key)) ctx.renders.set(key, Promise.resolve().then(() => ctx.opt.renderBg(bg)));
  return ctx.renders.get(key);
}

// Everything is embedded right away (not when saving), so a page that fails fails here, on its own.
async function embedPdfPage(P, doc, src, num, copier) {
  if (!(Number.isInteger(num) && num >= 1 && num <= src.getPageCount())) throw failure('missing-page', `no page ${num}`);
  const page = src.getPage(num - 1);
  const view = pageView(P, page.node);
  const contents = page.node.Contents();
  if (!contents) return null; // an empty page: nothing to draw underneath
  // decode first: a page pdf-lib cannot read then leaves nothing behind in the output
  const streams = contents instanceof P.PDFArray ? Array.from({ length: contents.size() }, (_, i) => contents.lookup(i)) : [contents];
  for (const st of streams) {
    if (st instanceof P.PDFRawStream) P.decodePDFRawStream(st).decode();
    else if (!(st instanceof P.PDFContentStream)) throw new Error('page content is not a stream');
  }
  const leaf = copier.copy(bareLeaf(P, page.node));
  const [x1, y1, x2, y2] = view.box;
  const embedder = await P.PDFPageEmbedder.for(leaf, { left: x1, bottom: y1, right: x2, top: y2 }, [1, 0, 0, 1, 0, 0]);
  return { ref: await embedder.embedIntoContext(doc.context), m: view.m, w: view.w, h: view.h };
}

async function embedPicture(P, doc, pic) {
  const b = pic?.bytes;
  const bytes = b instanceof Uint8Array ? b : b instanceof ArrayBuffer ? new Uint8Array(b) : null;
  if (!bytes || !bytes.length) throw new Error('no image');
  // what the bytes are wins over what they are called
  const png = bytes[0] === 0x89 && bytes[1] === 0x50 ? true : bytes[0] === 0xff && bytes[1] === 0xd8 ? false : /png/i.test(pic.type || '');
  const embedder = await (png ? P.PngEmbedder : P.JpegEmbedder).for(bytes);
  return { image: true, ref: await embedder.embedIntoContext(doc.context) };
}

// What pdf.js shows of a page: the crop box clipped to the media box, turned clockwise by /Rotate.
// m maps user space onto that view (w x h, origin bottom left).
function pageView(P, leaf) {
  const get = name => {
    try { return leaf.context.lookup(leaf.getInheritableAttribute(P.PDFName.of(name))); } catch { return undefined; }
  };
  const rect = name => {
    const a = get(name);
    if (!(a instanceof P.PDFArray) || a.size() !== 4) return null;
    const v = [];
    for (let i = 0; i < 4; i++) {
      const x = a.lookup(i);
      if (!(x instanceof P.PDFNumber)) return null;
      v.push(x.asNumber());
    }
    const r = [Math.min(v[0], v[2]), Math.min(v[1], v[3]), Math.max(v[0], v[2]), Math.max(v[1], v[3])];
    return r[2] > r[0] && r[3] > r[1] ? r : null;
  };
  const media = rect('MediaBox') || [0, 0, 612, 792];
  const crop = rect('CropBox');
  let box = media;
  if (crop) {
    const r = [Math.max(crop[0], media[0]), Math.max(crop[1], media[1]), Math.min(crop[2], media[2]), Math.min(crop[3], media[3])];
    if (r[2] > r[0] && r[3] > r[1]) box = r;
  }
  const rv = get('Rotate');
  let rot = rv instanceof P.PDFNumber ? rv.asNumber() : 0;
  rot = rot % 90 ? 0 : ((rot % 360) + 360) % 360;
  const [x1, y1, x2, y2] = box;
  const m = {
    0: [1, 0, 0, 1, -x1, -y1],
    90: [0, -1, 1, 0, -y1, x2], // the top edge becomes the right edge
    180: [-1, 0, 0, -1, x2, y2],
    270: [0, 1, -1, 0, y2, -x1],
  }[rot];
  const turned = rot === 90 || rot === 270;
  return { box, m, w: turned ? y2 - y1 : x2 - x1, h: turned ? x2 - x1 : y2 - y1 };
}

// A copy of the page with only what drawing it needs, so that embedding does not drag along
// annotations, link targets and through them the rest of the source document.
const KEEP = ['Type', 'Contents', 'Resources', 'MediaBox', 'CropBox', 'Rotate'];
function bareLeaf(P, leaf) {
  const bare = leaf.clone();
  for (const name of ['Resources', 'MediaBox', 'CropBox', 'Rotate']) {
    const key = P.PDFName.of(name), v = leaf.getInheritableAttribute(key);
    if (v && !bare.get(key)) bare.set(key, v);
  }
  const keep = new Set(KEEP.map(n => P.PDFName.of(n)));
  for (const [key] of bare.entries()) if (!keep.has(key)) bare.delete(key);
  return bare;
}
