import test, { after } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import crypto from 'node:crypto';
import { inkPdf } from '../static/js/inkpdf.js';
import { paperId } from '../static/js/ink.js';

// the vendored UMD build; under require() it fills module.exports instead of window.PDFLib
const P = createRequire(import.meta.url)('../static/vendor/pdf-lib/pdf-lib.min.js');

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'paigares-inkpdf-'));
after(() => fs.rmSync(dir, { recursive: true, force: true }));

const A4 = [595.28, 841.89];
const DPI = 40;
const K = 595.2756 / 1000; // pt per page unit on an A4-wide page

// ------------------------------------------------------------------ helpers

const line = (x0, y0, x1, y1, n, pf = () => 0.5) =>
  Array.from({ length: n }, (_, i) => { const t = i / (n - 1); return [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, pf(t)]; });

function write(name, bytes) {
  const file = path.join(dir, name);
  fs.writeFileSync(file, bytes);
  return file;
}

function pdfinfo(file) {
  const out = execFileSync('pdfinfo', ['-f', '1', '-l', '9999', file], { encoding: 'utf8' });
  const field = name => out.match(new RegExp(`^${name}:\\s*(.*)$`, 'm'))?.[1].trim();
  return {
    count: Number(field('Pages')),
    sizes: [...out.matchAll(/^Page\s+\d+ size:\s+([\d.]+) x ([\d.]+) pts/gm)].map(m => [Number(m[1]), Number(m[2])]),
    title: field('Title'), author: field('Author'), creator: field('Creator'), producer: field('Producer'),
  };
}

// 8-bit PNG (as pdftoppm writes it) to pixels
function readPng(file) {
  const buf = fs.readFileSync(file);
  let pos = 8, w = 0, h = 0, type = 0;
  const idat = [];
  while (pos < buf.length) {
    const len = buf.readUInt32BE(pos), kind = buf.toString('latin1', pos + 4, pos + 8), data = buf.subarray(pos + 8, pos + 8 + len);
    if (kind === 'IHDR') {
      w = data.readUInt32BE(0); h = data.readUInt32BE(4); type = data[9];
      assert.equal(data[8], 8, 'bit depth');
      assert.equal(data[12], 0, 'not interlaced');
    } else if (kind === 'IDAT') idat.push(data);
    else if (kind === 'IEND') break;
    pos += 12 + len;
  }
  const ch = { 0: 1, 2: 3, 4: 2, 6: 4 }[type];
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = w * ch, px = Buffer.alloc(h * stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], o = y * (stride + 1) + 1;
    for (let x = 0; x < stride; x++) {
      const a = x >= ch ? px[y * stride + x - ch] : 0, b = y ? px[(y - 1) * stride + x] : 0, c = x >= ch && y ? px[(y - 1) * stride + x - ch] : 0;
      let pred = 0;
      if (f === 1) pred = a;
      else if (f === 2) pred = b;
      else if (f === 3) pred = (a + b) >> 1;
      else if (f === 4) { const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c); pred = pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
      px[y * stride + x] = (raw[o + x] + pred) & 255;
    }
  }
  const at = (x, y) => { const i = y * stride + x * ch; return ch >= 3 ? [px[i], px[i + 1], px[i + 2]] : [px[i], px[i], px[i]]; };
  // mean colour of the 3x3 pixels around (x, y)
  const rgb = (x, y) => {
    x = Math.round(x); y = Math.round(y);
    const s = [0, 0, 0];
    let n = 0;
    for (let j = Math.max(0, y - 1); j <= Math.min(h - 1, y + 1); j++) for (let i = Math.max(0, x - 1); i <= Math.min(w - 1, x + 1); i++) { at(i, j).forEach((v, c) => (s[c] += v)); n++; }
    return s.map(v => Math.round(v / n));
  };
  const near = (x, y) => {
    const out = [];
    x = Math.floor(x); y = Math.floor(y);
    for (let j = Math.max(0, y - 1); j <= Math.min(h - 1, y + 1); j++) for (let i = Math.max(0, x - 1); i <= Math.min(w - 1, x + 1); i++) out.push(at(i, j));
    return out;
  };
  // mean darkness (255 - green) of row y over [x0, x1)
  const rowInk = (y, x0, x1) => { let s = 0; for (let x = x0; x < x1; x++) s += 255 - at(x, y)[1]; return s / (x1 - x0); };
  return { w, h, at, rgb, near, rowInk };
}

let renders = 0;
function render(file, page, dpi = DPI, extra = []) {
  const out = path.join(dir, `r${++renders}`);
  execFileSync('pdftoppm', ['-r', String(dpi), '-png', '-f', String(page), '-l', String(page), '-singlefile', ...extra, file, out]);
  return readPng(`${out}.png`);
}

const px = (units, k = K, dpi = DPI) => (units * k * dpi) / 72;
const isDark = c => Math.max(...c) < 90;
const isWhite = c => Math.min(...c) > 240;
const dark = (img, x, y) => img.near(x, y).some(isDark); // ink at (x, y), give or take a pixel
const white = (img, x, y) => img.near(x, y).every(isWhite); // nothing at all around (x, y)
const sizeIs = (got, want) => Math.abs(got[0] - want[0]) < 0.05 && Math.abs(got[1] - want[1]) < 0.05;

// ------------------------------------------------------------------ an A4 page and endless pages

const a4 = {
  id: 'a4', format: 'a4', paper: 'grid', strokes: [
    { id: 'm', tool: 'marker', pts: line(50, 212, 750, 212, 30) }, // drawn first: under the black stroke
    { id: 'b', tool: 'ball', color: '#000000', width: 20, pts: line(100, 200, 500, 200, 41) },
    { id: 'r', tool: 'pen', color: '#c22f2f', width: 6, pts: line(100, 500, 800, 500, 80, t => 0.5 + 0.5 * Math.sin(t * 9)) },
    { id: 'd', tool: 'ball', color: '#000000', width: 12, pts: [[700, 900, 0.5]] },
    { id: 'o', tool: 'ball', color: '#000000', width: 12, pts: line(900, 1300, 1300, 1700, 20) }, // runs off the page
  ],
};
const endless = {
  id: 'e', format: 'endless', paper: 'lined', strokes: [
    { id: 'v', tool: 'ball', color: '#000000', width: 10, pts: line(500, 1300, 500, 1500, 30) }, // across the first cut
    { id: 'z', tool: 'ball', color: '#000000', width: 10, pts: line(200, 2990, 260, 3000, 5) },
  ],
};
const wide = {
  id: 'w', format: 'endless', paper: 'dotted', strokes: [
    { id: 'l', tool: 'ball', color: '#000000', width: 10, pts: line(100, 100, 150, 100, 5) },
    { id: 'x', tool: 'ball', color: '#000000', width: 10, pts: line(1380, 900, 1400, 1000, 5) },
  ],
};

const plain = inkPdf(P, [a4, endless, wide], { title: 'Paigares Test', author: 'Tester' }).then(b => write('plain.pdf', b));

test('pages, sizes and metadata', async () => {
  const info = pdfinfo(await plain);
  assert.equal(info.count, 1 + 3 + 1, 'A4 page, endless page in three slices, wide page in one');
  for (const s of info.sizes) assert.ok(sizeIs(s, A4), `A4: ${s}`);
  assert.equal(info.title, 'Paigares Test');
  assert.equal(info.author, 'Tester');
  assert.equal(info.creator, 'Paigares');
  assert.equal(info.producer, 'Paigares (pdf-lib)');
});

test('A4 page: ink, marker under ink, paper, empty space', async () => {
  const img = render(await plain, 1);
  assert.equal(img.w, Math.ceil(px(1000)));
  assert.ok(dark(img, px(300), px(200)), `black stroke: ${img.rgb(px(300), px(200))}`);
  assert.ok(dark(img, px(700), px(900)), 'a single point is a dot');
  // the red pen: pressure 1 at x = 222, 0 at x = 467; its colour, and its width in pixels at 150 dpi
  const red = img.rgb(px(222), px(500));
  assert.ok(red[0] > 150 && red[1] < 120 && red[2] < 120 && red[0] - red[1] > 60, `red pen stroke: ${red}`);
  const fine = render(await plain, 1, 150);
  const across = x => { let n = 0; for (let y = Math.floor(px(470, K, 150)); y < px(530, K, 150); y++) { const [r, g] = fine.at(Math.floor(px(x, K, 150)), y); n += (r - g) / 120; } return n; };
  const thick = across(222), thin = across(467); // 6 (0.45 + 0.9 p) units: 8.1 and 2.7
  assert.ok(thick > 2.4 * thin && thin > 1, `pressure makes the line ${thick} vs ${thin} px wide`);
  const hl = img.rgb(px(650), px(212)); // marker over paper: multiplied #f5d33f at 40 %
  assert.ok(hl[0] > 215 && hl[1] > 200 && hl[2] < 215 && hl[0] - hl[2] > 35, `marker is yellowish: ${hl}`);
  assert.ok(hl[2] > 140, `and see-through (opaque #f5d33f would be 245,211,63): ${hl}`);
  assert.ok(white(img, px(15.6 + 31.25 * 8), px(15.6 + 31.25 * 30)), 'empty grid cell is white');
  assert.ok(white(img, px(15.6 + 31.25 * 25), px(15.6 + 31.25 * 40)), 'another empty grid cell');
  assert.ok(dark(img, px(990), px(1390)), 'a stroke running off the page is drawn up to the edge');
  // the grid: at 100 dpi a grid line is visibly grey, the middle of a cell is not
  const hi = render(await plain, 1, 100);
  const gy = Math.floor(px(31.25 * 20, K, 100)), cy = Math.floor(px(31.25 * 20.5, K, 100));
  const onLine = Math.max(...[gy - 1, gy, gy + 1].map(y => hi.rowInk(y, 300, 500))), inCell = hi.rowInk(cy, 300, 500);
  assert.ok(onLine > 5 && inCell < 3, `grid line ${onLine} vs cell ${inCell}`);
});

test('endless page: A4 slices, a stroke across a cut is on both slices', async () => {
  const file = await plain;
  const sliceH = 841.8898 / K; // 1414.28 units
  const s1 = render(file, 2), s2 = render(file, 3), s3 = render(file, 4);
  assert.ok(dark(s1, px(500), px(1380)), 'end of slice 1');
  assert.ok(dark(s2, px(500), px(1450 - sliceH)), 'start of slice 2');
  assert.ok(white(s2, px(500), px(1625 - sliceH)), 'below the stroke on slice 2');
  assert.ok(dark(s3, px(230), px(2995 - 2 * sliceH)), 'last stroke on slice 3');
  const lined = render(file, 2, 72), mx = Math.floor(px(100, K, 72)), my = Math.floor(px(725, K, 72)); // lined: reddish margin at x = 100
  const reddish = x => { const [r, g] = lined.at(x, my); return r - g; };
  assert.ok(Math.max(reddish(mx - 1), reddish(mx), reddish(mx + 1)) > 8 && reddish(mx + 20) < 3, `margin line ${reddish(mx)}`);
});

test('paper ids of older notebooks (German) still draw their paper', async () => {
  assert.deepEqual(['kaestchen', 'linien', 'punkte', 'blanko', 'grid', 'lined', undefined].map(p => paperId(p)), ['grid', 'lined', 'dotted', 'blank', 'grid', 'lined', 'grid']);
  const file = write('old-ids.pdf', await inkPdf(P, [{ id: 'k', format: 'a4', paper: 'kaestchen', strokes: [] }, { id: 'l', format: 'a4', paper: 'linien', strokes: [] }]));
  const grid = render(file, 1, 100);
  const gy = Math.floor(px(31.25 * 20, K, 100)), cy = Math.floor(px(31.25 * 20.5, K, 100));
  const onLine = Math.max(...[gy - 1, gy, gy + 1].map(y => grid.rowInk(y, 300, 500))), inCell = grid.rowInk(cy, 300, 500);
  assert.ok(onLine > 5 && inCell < 3, `'kaestchen' is the grid: line ${onLine} vs cell ${inCell}`);
  const lined = render(file, 2, 72), mx = Math.floor(px(100, K, 72)), my = Math.floor(px(725, K, 72));
  const reddish = x => { const [r, g] = lined.at(x, my); return r - g; };
  assert.ok(Math.max(reddish(mx - 1), reddish(mx), reddish(mx + 1)) > 8, `'linien' is lined paper with its margin line: ${reddish(mx)}`);
});

test('endless page wider than 1000 units is scaled down to A4 width', async () => {
  const img = render(await plain, 5);
  const k = 595.2756 / (1400 + 60);
  assert.ok(dark(img, px(125, k), px(100, k)), 'left stroke');
  assert.ok(dark(img, px(1390, k), px(950, k)), 'right stroke still on the page');
  assert.ok(img.w - px(1390, k) > 5, 'and not at the very edge');
});

// ------------------------------------------------------------------ pages of an imported PDF

async function sourcePdf() {
  const doc = await P.PDFDocument.create();
  const { rgb, degrees } = P;
  let p = doc.addPage([595, 842]); // 1: portrait, blue square top left
  p.drawRectangle({ x: 50, y: 692, width: 100, height: 100, color: rgb(0, 0, 1) });
  p = doc.addPage([842, 595]); // 2: landscape, green square top right
  p.drawRectangle({ x: 692, y: 445, width: 100, height: 100, color: rgb(0, 0.6, 0) });
  p = doc.addPage([595, 842]); // 3: portrait, shown turned by /Rotate 90: its top left ends up top right
  p.drawRectangle({ x: 20, y: 742, width: 100, height: 80, color: rgb(1, 0, 1) });
  p.drawRectangle({ x: 400, y: 100, width: 150, height: 40, color: rgb(0, 0.5, 0.5) });
  p.setRotation(degrees(90));
  p = doc.addPage([600, 800]); // 4: a crop box; the black square lies outside of it
  p.drawRectangle({ x: 0, y: 0, width: 90, height: 90, color: rgb(0, 0, 0) });
  p.drawRectangle({ x: 100, y: 600, width: 100, height: 100, color: rgb(1, 0.5, 0) });
  p.setCropBox(100, 100, 400, 600);
  p = doc.addPage([600, 800]); // 5: media box off the origin, crop box, /Rotate 270
  p.setMediaBox(-50, 100, 600, 800);
  p.setCropBox(0, 150, 500, 600);
  p.drawRectangle({ x: 0, y: 650, width: 100, height: 100, color: rgb(0, 0.8, 0.8) });
  p.drawRectangle({ x: -50, y: 100, width: 40, height: 40, color: rgb(0, 0, 0) });
  p.setRotation(degrees(270));
  return doc.save();
}

// sizes as pdf.js shows the pages (crop box, turned)
const SHOWN = [[595, 842], [842, 595], [842, 595], [400, 600], [600, 500]];
const src = sourcePdf().then(b => write('source.pdf', b));
let loads = 0, bgFallbacks = null;
const bgPages = SHOWN.map(([w, h], i) => ({ id: `bg${i}`, format: 'a4', paper: 'grid', bg: { file: 'source.pdf', page: i + 1, w, h }, strokes: [] }));
// ink near the top left of the turned page, in page units (1000 wide)
bgPages[2].strokes.push({ id: 'i', tool: 'ball', color: '#000000', width: 10, pts: line(50, 60, 250, 60, 20) });
const withBg = src.then(file => inkPdf(P, bgPages, {
  loadFile: async name => { loads++; assert.equal(name, 'source.pdf'); return fs.readFileSync(file); },
})).then(b => { bgFallbacks = b.fallbacks; return write('bg.pdf', b); });

test('PDF backgrounds: page sizes as shown, source loaded once', async () => {
  const info = pdfinfo(await withBg);
  assert.equal(info.count, SHOWN.length);
  info.sizes.forEach((s, i) => assert.ok(sizeIs(s, SHOWN[i]), `page ${i + 1}: ${s} vs ${SHOWN[i]}`));
  assert.equal(loads, 1);
  assert.deepEqual(bgFallbacks, [], 'every page embedded as vectors');
});

test('PDF backgrounds look like the source page rendered on its own (rotation, crop box)', async () => {
  const [file, source] = [await withBg, await src];
  for (let i = 1; i <= SHOWN.length; i++) {
    const got = render(file, i), want = render(source, i, DPI, ['-cropbox']);
    assert.equal(got.w, want.w, `page ${i} width`);
    assert.equal(got.h, want.h, `page ${i} height`);
    const ink = i === 3 ? [px(40, 0.842), px(45, 0.842), px(260, 0.842), px(75, 0.842)] : null; // our own ink
    let bad = 0, colored = 0;
    for (let y = 0; y < got.h; y++) {
      for (let x = 0; x < got.w; x++) {
        if (ink && x >= ink[0] && x <= ink[2] && y >= ink[1] && y <= ink[3]) continue;
        const a = got.at(x, y), b = want.at(x, y);
        if (Math.max(...a.map((v, c) => Math.abs(v - b[c]))) > 60) bad++;
        if (!isWhite(b)) colored++;
      }
    }
    assert.ok(colored > 100, `page ${i} has something on it`);
    assert.ok(bad < got.w * got.h * 0.003, `page ${i}: ${bad} pixels differ`);
  }
});

test('ink on a turned PDF page lands on the page as shown', async () => {
  const img = render(await withBg, 3);
  const k = 842 / 1000;
  assert.ok(dark(img, px(150, k), px(60, k)), 'ink near the top left');
  const mag = img.rgb(px(782 / 0.842, k), px(70 / 0.842, k)); // magenta square: top right as shown
  assert.ok(mag[0] > 200 && mag[1] < 80 && mag[2] > 200, `magenta at the top right: ${mag}`);
  assert.ok(white(img, px(60, k), px(500, k)), 'no paper pattern under a PDF page');
});

// ------------------------------------------------------------------ when a PDF page cannot be embedded

// what pdf.js would make of a page: a picture of what is shown (crop box, turned)
function picture(file, page, jpg = false, dpi = 120) {
  const out = path.join(dir, `pic${++renders}`);
  execFileSync('pdftoppm', ['-r', String(dpi), jpg ? '-jpeg' : '-png', '-f', String(page), '-l', String(page), '-singlefile', '-cropbox', file, out]);
  return fs.readFileSync(`${out}.${jpg ? 'jpg' : 'png'}`);
}

function rc4(key, data) {
  const s = Array.from({ length: 256 }, (_, i) => i);
  for (let i = 0, j = 0; i < 256; i++) { j = (j + s[i] + key[i % key.length]) & 255; [s[i], s[j]] = [s[j], s[i]]; }
  const out = new Uint8Array(data.length);
  for (let n = 0, i = 0, j = 0; n < data.length; n++) {
    i = (i + 1) & 255; j = (j + s[i]) & 255; [s[i], s[j]] = [s[j], s[i]];
    out[n] = data[n] ^ s[(s[i] + s[j]) & 255];
  }
  return out;
}

// Encrypted the way lecture PDFs often are: opens without a password (empty user password), editing
// is locked by an owner password. Standard security handler, RC4 with 40 bit keys (R2).
async function encryptPdf(bytes) {
  const doc = await P.PDFDocument.load(bytes, { updateMetadata: false });
  const ctx = doc.context;
  ctx.trailerInfo.Info = undefined; // its strings would need encrypting too
  const PAD = Buffer.from('28bf4e5e4e758a4164004e56fffa01082e2e00b6d0683e802f0ca9fe6453697a', 'hex');
  const md5 = (...parts) => crypto.createHash('md5').update(Buffer.concat(parts.map(b => Buffer.from(b)))).digest();
  const padded = pw => Buffer.concat([Buffer.from(pw, 'latin1'), PAD]).subarray(0, 32);
  const perms = -60; // printing allowed; changing, copying, annotating not
  const pb = Buffer.alloc(4);
  pb.writeInt32LE(perms);
  const id = crypto.randomBytes(16);
  const O = rc4(md5(padded('owner')).subarray(0, 5), padded(''));
  const key = md5(padded(''), O, pb, id).subarray(0, 5);
  const U = rc4(key, PAD);
  for (const [ref, obj] of ctx.enumerateIndirectObjects()) {
    if (!(obj instanceof P.PDFRawStream)) continue;
    const n = ref.objectNumber, g = ref.generationNumber;
    const k = md5(key, [n & 255, (n >> 8) & 255, (n >> 16) & 255, g & 255, (g >> 8) & 255]).subarray(0, 10);
    ctx.assign(ref, P.PDFRawStream.of(obj.dict, rc4(k, obj.contents)));
  }
  const hex = b => P.PDFHexString.of(Buffer.from(b).toString('hex'));
  ctx.trailerInfo.Encrypt = ctx.register(ctx.obj({ Filter: 'Standard', V: 1, R: 2, O: hex(O), U: hex(U), P: perms }));
  ctx.trailerInfo.ID = ctx.obj([hex(id), hex(id)]);
  return doc.save({ useObjectStreams: false });
}

const locked = src.then(async file => write('locked.pdf', await encryptPdf(fs.readFileSync(file))));

// pixels of two renders of one page that differ clearly, outside of box [x0, y0, x1, y1]
function differing(a, b, box = null) {
  let bad = 0;
  for (let y = 0; y < a.h; y++) {
    for (let x = 0; x < a.w; x++) {
      if (box && x >= box[0] && x <= box[2] && y >= box[1] && y <= box[3]) continue;
      const p = a.at(x, y), q = b.at(x, y);
      if (Math.max(...p.map((v, c) => Math.abs(v - q[c]))) > 60) bad++;
    }
  }
  return bad;
}

test('the encrypted test file is the real thing: poppler opens it without a password', async () => {
  const [file, plainSrc] = [await locked, await src];
  assert.match(execFileSync('pdfinfo', [file], { encoding: 'utf8' }), /^Encrypted:\s+yes/m);
  await assert.rejects(P.PDFDocument.load(fs.readFileSync(file)), /encrypted/);
  const a = render(file, 1), b = render(plainSrc, 1);
  assert.equal(differing(a, b), 0);
});

test('encrypted PDF: pictures from renderBg, stretched to the page, ink on top', async () => {
  const file = await locked;
  const calls = [];
  const renderBg = async bg => {
    calls.push(bg.page);
    const jpg = bg.page === 3;
    return { bytes: new Uint8Array(picture(file, bg.page, jpg)), type: jpg ? 'jpg' : 'png' };
  };
  const ink = { id: 'i', tool: 'ball', color: '#000000', width: 12, pts: line(40, 168, 300, 168, 20) }; // across the blue square
  const pages = [
    { id: 1, bg: { file: 'locked.pdf', page: 1, w: 595, h: 842 }, strokes: [ink] },
    { id: 2, bg: { file: 'locked.pdf', page: 3, w: 842, h: 595 }, strokes: [{ ...ink, pts: line(50, 60, 250, 60, 20) }] },
    { id: 3, bg: { file: 'locked.pdf', page: 1, w: 595, h: 842 }, strokes: [] },
  ];
  const bytes = await inkPdf(P, pages, { loadFile: async () => fs.readFileSync(file), renderBg });
  assert.deepEqual(calls.sort(), [1, 3], 'each page rendered once');
  assert.deepEqual(bytes.fallbacks.map(f => [f.file, f.page, f.reason, f.image]), [['locked.pdf', 1, 'encrypted', true], ['locked.pdf', 3, 'encrypted', true]]);
  const out = write('from-locked.pdf', bytes);
  const info = pdfinfo(out);
  assert.equal(info.count, 3);
  [[595, 842], [842, 595], [595, 842]].forEach((want, i) => assert.ok(sizeIs(info.sizes[i], want), `page ${i + 1}: ${info.sizes[i]}`));

  const k1 = 0.595, k3 = 0.842;
  const p1 = render(out, 1);
  assert.ok(dark(p1, px(200, k1), px(168, k1)), 'ink over the blue square');
  const blue = p1.rgb(px(200, k1), px(220, k1));
  assert.ok(blue[2] > 180 && blue[0] < 80 && blue[1] < 80, `the picture underneath: ${blue}`);
  assert.ok(white(p1, px(400, k1), px(168, k1)), 'white beside it');
  // apart from the ink, the pages look like the plain source page (as pictures, a little blurred)
  const plainSrc = await src;
  const inkBox = [px(30, k1), px(150, k1), px(310, k1), px(186, k1)];
  assert.ok(differing(p1, render(plainSrc, 1), inkBox) < p1.w * p1.h * 0.01, 'page 1 like the source');
  const p2 = render(out, 2);
  assert.ok(dark(p2, px(150, k3), px(60, k3)), 'ink at the top left of the turned page');
  const mag = p2.rgb(px(782 / k3, k3), px(70 / k3, k3));
  assert.ok(mag[0] > 200 && mag[1] < 80 && mag[2] > 200, `magenta at the top right: ${mag}`);
  assert.ok(differing(p2, render(plainSrc, 3, DPI, ['-cropbox']), [px(40, k3), px(45, k3), px(260, k3), px(75, k3)]) < p2.w * p2.h * 0.01, 'page 2 like the source');
  assert.ok(differing(render(out, 3), render(plainSrc, 1)) < p1.w * p1.h * 0.01, 'page 3 like the source');
});

test('broken background pages do not stop the export, and the other pages stay right', async () => {
  const good = fs.readFileSync(await src);
  const filtered = await P.PDFDocument.create(); // content in a compression pdf-lib cannot read
  filtered.addPage([595, 842]).node.set(P.PDFName.of('Contents'), filtered.context.register(filtered.context.stream(new Uint8Array([1, 2, 3, 4]), { Filter: 'JBIG2Decode' })));
  const files = { 'source.pdf': good, 'broken.pdf': new TextEncoder().encode('%PDF-1.7 nonsense'), 'filter.pdf': await filtered.save() };
  const loadFile = async name => {
    if (!files[name]) throw new Error(`404 ${name}`);
    return files[name];
  };
  const renderBg = async bg => {
    if (bg.file !== 'filter.pdf') throw new Error('pdf.js cannot read it either');
    return { bytes: picture(await src, 1), type: 'png' };
  };
  const ink = { id: 'i', tool: 'ball', color: '#000000', width: 12, pts: line(300, 300, 700, 300, 20) };
  const pages = [
    { id: 1, bg: { file: 'source.pdf', page: 2, w: 842, h: 595 }, strokes: [] },
    { id: 2, bg: { file: 'broken.pdf', page: 1, w: 595, h: 842 }, strokes: [ink] },
    { id: 3, bg: { file: 'source.pdf', page: 9, w: 595, h: 842 }, strokes: [ink] },
    { id: 4, bg: { file: 'gone.pdf', page: 1, w: 595, h: 842 }, strokes: [ink] },
    { id: 5, bg: { file: 'filter.pdf', page: 1, w: 595, h: 842 }, strokes: [ink] },
    { id: 6, format: 'a4', paper: 'blank', strokes: [ink] },
  ];
  const bytes = await inkPdf(P, pages, { loadFile, renderBg });
  const fb = Object.fromEntries(bytes.fallbacks.map(f => [`${f.file}:${f.page}`, f]));
  assert.deepEqual(Object.keys(fb).sort(), ['broken.pdf:1', 'filter.pdf:1', 'gone.pdf:1', 'source.pdf:9']);
  assert.deepEqual([fb['broken.pdf:1'].reason, fb['broken.pdf:1'].image], ['unreadable', false]);
  assert.deepEqual([fb['source.pdf:9'].reason, fb['source.pdf:9'].image], ['missing-page', false]);
  assert.deepEqual([fb['gone.pdf:1'].reason, fb['gone.pdf:1'].image], ['load', false]);
  assert.deepEqual([fb['filter.pdf:1'].reason, fb['filter.pdf:1'].image], ['embed', true]);
  assert.match(fb['broken.pdf:1'].detail, /renderBg: pdf\.js cannot read it either/);

  const out = write('partly-broken.pdf', bytes);
  const info = pdfinfo(out);
  assert.equal(info.count, 6);
  pages.forEach((pg, i) => assert.ok(sizeIs(info.sizes[i], pg.bg ? [pg.bg.w, pg.bg.h] : A4), `page ${i + 1}: ${info.sizes[i]}`));
  const p1 = render(out, 1);
  assert.equal(differing(p1, render(await src, 2)), 0, 'the good page is untouched');
  for (const n of [2, 3, 4, 6]) {
    const img = render(out, n);
    assert.ok(dark(img, px(500, 0.595), px(300, 0.595)), `ink on page ${n}`);
    assert.ok(white(img, px(500, 0.595), px(600, 0.595)), `nothing else on page ${n}`);
  }
  const p5 = render(out, 5);
  assert.ok(dark(p5, px(500, 0.595), px(300, 0.595)), 'ink on the page from a picture');
  const blue = p5.rgb(px(168, 0.595), px(168, 0.595));
  assert.ok(blue[2] > 180 && blue[0] < 80, `and the picture: ${blue}`);
});

test('without renderBg a broken page keeps its ink, and without loadFile too', async () => {
  const ink = { id: 'i', tool: 'ball', color: '#000000', width: 12, pts: line(300, 300, 700, 300, 20) };
  const bg = { file: 'broken.pdf', page: 1, w: 595, h: 842 };
  const a = await inkPdf(P, [{ id: 1, bg, strokes: [ink] }], { loadFile: async () => new Uint8Array([1, 2, 3]) });
  assert.deepEqual(a.fallbacks.map(f => [f.reason, f.image]), [['unreadable', false]]);
  const b = await inkPdf(P, [{ id: 1, bg, strokes: [ink] }]);
  assert.deepEqual(b.fallbacks.map(f => [f.reason, f.image]), [['no-loadFile', false]]);
  const img = render(write('ink-only.pdf', a), 1);
  assert.ok(dark(img, px(500, 0.595), px(300, 0.595)), 'ink');
  assert.deepEqual((await inkPdf(P, [a4])).fallbacks, [], 'pages without PDF: nothing to report');
});

test('if writing the PDF fails, the export is made again with pictures of the PDF pages', async () => {
  const file = await src;
  let made = 0;
  const flaky = { // pdf-lib whose first document cannot be saved
    ...P,
    PDFDocument: {
      load: (...a) => P.PDFDocument.load(...a),
      create: async (...a) => {
        const doc = await P.PDFDocument.create(...a);
        if (++made === 1) doc.save = async () => { throw new Error('broke while writing'); };
        return doc;
      },
    },
  };
  const ink = { id: 'i', tool: 'ball', color: '#000000', width: 12, pts: line(40, 168, 300, 168, 20) };
  const pages = [{ id: 1, bg: { file: 'source.pdf', page: 1, w: 595, h: 842 }, strokes: [ink] }, a4];
  let pictures = 0;
  const bytes = await inkPdf(flaky, pages, {
    loadFile: async () => fs.readFileSync(file),
    renderBg: async bg => { pictures++; return { bytes: picture(file, bg.page), type: 'png' }; },
  });
  assert.equal(made, 2);
  assert.equal(pictures, 1);
  assert.deepEqual(bytes.fallbacks.map(f => [f.page, f.reason, f.image, f.detail]), [[1, 'save', true, 'broke while writing']]);
  const out = write('second-try.pdf', bytes);
  assert.equal(pdfinfo(out).count, 2);
  const img = render(out, 1);
  assert.ok(dark(img, px(200, 0.595), px(168, 0.595)), 'ink');
  const blue = img.rgb(px(200, 0.595), px(220, 0.595));
  assert.ok(blue[2] > 180 && blue[0] < 80, `picture underneath: ${blue}`);
});

// ------------------------------------------------------------------ speed

test('2000 strokes of 80 points on one page in under 2 s', async () => {
  const tools = [undefined, 'pen', 'ball', 'pencil', 'marker'];
  const strokes = [];
  for (let s = 0; s < 2000; s++) {
    const x0 = 40 + (s % 40) * 23, y0 = 40 + Math.floor(s / 40) * 27;
    const pts = [];
    for (let i = 0; i < 80; i++) pts.push([x0 + i * 0.25 + 7 * Math.sin(i / 4 + s), y0 + 9 * Math.cos(i / 6 + s), 0.5 + 0.45 * Math.sin(i / 9 + s)]);
    strokes.push({ id: `s${s}`, tool: tools[s % tools.length], pts });
  }
  const t0 = performance.now();
  const bytes = await inkPdf(P, [{ id: 'big', format: 'a4', paper: 'dotted', strokes }]);
  const ms = performance.now() - t0;
  assert.ok(ms < 2000, `${Math.round(ms)} ms`);
  assert.equal(pdfinfo(write('big.pdf', bytes)).count, 1);
});
