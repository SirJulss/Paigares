// End-to-end run of the app in headless Chromium: write synthetic handwriting with a simulated pen,
// let the real models read it, then try scratch-out, eraser, lasso, undo, saving and the PDF.
//   paigares --no-window --port 8790 &   then   node tools/e2e.mjs [http://127.0.0.1:8790] [outdir]
import { createRequire } from 'node:module';
import fs from 'node:fs';
import { Pen } from './synth.mjs';
import * as P from './demo_pages.mjs';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const BASE = process.argv[2] || 'http://127.0.0.1:8790';
const OUT = process.argv[3] || '.';
const log = (...a) => console.log(new Date().toISOString().slice(11, 19), ...a);
const fail = msg => { console.error('FAIL:', msg); process.exitCode = 1; };

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1400, height: 950 }, deviceScaleFactor: 1 });
const errors = [];
page.on('pageerror', e => errors.push(e.message));
page.on('console', m => m.type() === 'error' && errors.push(m.text()));

await page.goto(BASE + '/');
const slug = await page.evaluate(async () => {
  const title = 'E2E Test ' + Date.now();
  // the notes written below are German: the notebook says so, whatever language the browser is set to
  const notebook = { title, settings: { lang: 'de', format: 'endless', paper: 'grid' }, nextId: 1, pages: [{ id: 'p1', format: 'endless', paper: 'grid', strokes: [] }] };
  const r = await fetch('/api/notebooks', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title, notebook }) });
  return (await r.json()).slug;
});
await page.goto(`${BASE}/#/n/${slug}`);
await page.waitForFunction(() => window.paigares?.S.nb && window.paigares.sheet.w > 0);

// write with a simulated pen: pointer events with pointerType "pen" and pressure, like a stylus
// (coordinates in page units of page `pageIx`; the sheet stacks the pages, so the page's top is added)
async function write(strokes, pageIx = 0) {
  await page.evaluate(async ([strokes, pageIx]) => {
    const { sheet } = window.paigares;
    const el = sheet.root, r = el.getBoundingClientRect();
    const X = x => r.left + 16 + (x - sheet.view.x) * sheet.s, Y = y => r.top + (sheet.layout[pageIx].top + y - sheet.view.y) * sheet.s;
    const fire = (type, p, extra = {}) => el.dispatchEvent(new PointerEvent(type, {
      pointerId: 7, pointerType: 'pen', isPrimary: true, bubbles: true, cancelable: true,
      clientX: X(p[0]), clientY: Y(p[1]), pressure: type === 'pointerup' ? 0 : 0.4 + 0.3 * Math.sin(p[0] / 9), buttons: type === 'pointerup' ? 0 : 1, button: 0, ...extra,
    }));
    for (const s of strokes) {
      fire('pointerdown', s[0]);
      for (const p of s.slice(1)) fire('pointermove', p);
      fire('pointerup', s[s.length - 1]);
      await new Promise(res => setTimeout(res, 0));
    }
  }, [strokes, pageIx]);
}
const strokesOf = pen => pen.strokes.map(s => s.pts.map(p => [p[0], p[1]]));
const waitRead = async (ms = 240000) => {
  const t0 = Date.now();
  await page.waitForTimeout(1200);
  await page.waitForFunction(() => {
    const k = window.paigares;
    return k.reader.busy === 0 && !document.querySelector('.mark.s-reading');
  }, null, { timeout: ms, polling: 500 });
  return ((Date.now() - t0) / 1000).toFixed(1);
};
const body = () => page.evaluate(() => window.paigares.S.doc.body);
const nStrokes = () => page.evaluate(() => window.paigares.S.nb.pages[0].strokes.length);

// 1. a page of notes, a truth table and an automaton
const pen = new Pen(21);
let { y } = P.textPage(pen, 40);
({ y } = P.tablePage(pen, y + 20));
P.automatonPage(pen, y + 20);
log('writing', pen.strokes.length, 'strokes');
await write(strokesOf(pen));
log('written; models reading …');
log('read in', await waitRead(), 's');
await page.screenshot({ path: `${OUT}/e2e-1-read.png` });
const b1 = await body();
fs.writeFileSync(`${OUT}/e2e-body.tex`, b1);
for (const [what, re] of [['section', /\\section\{/], ['itemize', /\\begin\{itemize\}/], ['tabular', /\\begin\{tabular\}\{@\{\}ccc@\{\}\}/], ['automaton', /\\node\[state, accepting\]/], ['no pending', /^(?![\s\S]*wird gelesen)/]]) {
  if (!re.test(b1)) fail(`expected ${what} in the LaTeX`);
  else log('ok:', what);
}

// 2. scribble over the fraction: it goes away
const before = await nStrokes();
const frac = await page.evaluate(() => {
  const u = window.paigares.S.doc.units.find(u => /frac/.test(u.latex));
  return u && u.box;
});
if (!frac) fail('fraction unit not found');
else {
  const [x0, y0, x1, y1] = frac, zz = [];
  for (let i = 0; i <= 8; i++) zz.push([i % 2 ? x1 + 4 : x0 - 4, y0 + ((y1 - y0) * i) / 8]);
  const dense = [];
  for (let i = 1; i < zz.length; i++) for (let t = 0; t < 1; t += 0.1) dense.push([zz[i - 1][0] + (zz[i][0] - zz[i - 1][0]) * t, zz[i - 1][1] + (zz[i][1] - zz[i - 1][1]) * t]);
  await write([dense]);
  await page.waitForTimeout(300);
  const after = await nStrokes();
  if (!(after < before - 4)) fail(`scratch-out removed ${before - after} strokes`);
  else log('ok: scratch-out removed', before - after, 'strokes');
  await page.evaluate(() => window.paigares.sheet.undo());
  await page.waitForTimeout(200);
  if ((await nStrokes()) !== before) fail('undo did not bring them back');
  else log('ok: undo brought them back');
}

// 3. the eraser takes one stroke, the lasso moves the table
await page.click('[data-tool=eraser]');
const victim = await page.evaluate(() => window.paigares.S.nb.pages[0].strokes.at(-1).pts[0]);
await write([[victim, [victim[0] + 2, victim[1] + 2]]]);
if ((await nStrokes()) !== before - 1) fail('eraser'); else log('ok: eraser');
await page.evaluate(() => window.paigares.sheet.undo());
await page.click('[data-tool=lasso]');
const tbl = await page.evaluate(() => window.paigares.S.doc.units.find(u => u.type === 'table').box);
const [a, bb, c, d] = [tbl[0] - 15, tbl[1] - 15, tbl[2] + 15, tbl[3] + 15];
const loop = [];
for (let t = 0; t <= 1; t += 0.05) loop.push([a + (c - a) * t, bb]);
for (let t = 0; t <= 1; t += 0.05) loop.push([c, bb + (d - bb) * t]);
for (let t = 0; t <= 1; t += 0.05) loop.push([c - (c - a) * t, d]);
for (let t = 0; t <= 1; t += 0.05) loop.push([a, d - (d - bb) * t]);
await write([loop]);
const nsel = await page.evaluate(() => window.paigares.sheet.sel?.ids.size || 0);
log('lasso selected', nsel);
const mid = [(tbl[0] + tbl[2]) / 2, (tbl[1] + tbl[3]) / 2];
await write([[mid, [mid[0] + 100, mid[1]], [mid[0] + 200, mid[1]]]]);
await page.waitForFunction(x0 => (window.paigares.S.doc.units.find(u => u.type === 'table')?.box[0] ?? x0) !== x0, tbl[0], { timeout: 5000 }).catch(() => {});
const tbl2 = await page.evaluate(() => window.paigares.S.doc.units.find(u => u.type === 'table')?.box);
if (!tbl2 || Math.abs(tbl2[0] - tbl[0] - 200) > 2) fail(`lasso move: ${tbl} -> ${tbl2}`); else log('ok: lasso moved the table, readings kept:', !/wird gelesen/.test(await body()));
// scale the selection at its lower right corner: the table grows, the readings stay
{
  const r0 = await page.evaluate(() => window.paigares.S.doc.units.find(u => u.type === 'table').box);
  const scr = await page.evaluate(() => window.paigares.sheet.selRect());
  // grab the handle in screen space and drag it outwards by 40%
  await page.evaluate(r => {
    const el = window.paigares.sheet.root, b = el.getBoundingClientRect();
    const fire = (type, x, y) => el.dispatchEvent(new PointerEvent(type, { pointerId: 8, pointerType: 'pen', isPrimary: true, bubbles: true, cancelable: true, clientX: b.left + x, clientY: b.top + y, pressure: 0.5, buttons: type === 'pointerup' ? 0 : 1, button: 0 }));
    const w = r[2] - r[0], h = r[3] - r[1];
    fire('pointerdown', r[2], r[3]);
    for (let i = 1; i <= 10; i++) fire('pointermove', r[2] + (w * 0.4 * i) / 10, r[3] + (h * 0.4 * i) / 10);
    fire('pointerup', r[2] + w * 0.4, r[3] + h * 0.4);
  }, scr);
  await page.waitForTimeout(400);
  const r1 = await page.evaluate(() => window.paigares.S.doc.units.find(u => u.type === 'table')?.box);
  const k = r1 && (r1[2] - r1[0]) / (r0[2] - r0[0]);
  if (!k || k < 1.25 || k > 1.55) fail(`lasso scale: factor ${k}`); else log('ok: lasso scaled the table by', k.toFixed(2), 'readings kept:', !/wird gelesen/.test(await body()));
  await page.evaluate(() => window.paigares.sheet.undo());
  await page.evaluate(() => window.paigares.sheet.clearSelection());
}
await page.click('[data-tool=pen]');

// a highlighter stroke over the heading: drawn, but not in the LaTeX
{
  const before2 = await body();
  await page.click('[data-tool=marker]');
  const h = await page.evaluate(() => window.paigares.S.doc.units[0].box);
  const line = []; for (let x = h[0]; x <= h[2]; x += 6) line.push([x, (h[1] + h[3]) / 2]);
  await write([line]);
  await page.waitForTimeout(600);
  const m = await page.evaluate(() => window.paigares.S.nb.pages[0].strokes.at(-1).tool);
  if (m !== 'marker') fail('highlighter stroke not stored as marker');
  else if ((await body()) !== before2) fail('highlighter changed the LaTeX'); else log('ok: highlighter, LaTeX unchanged');
  await page.click('[data-tool=pen]');
}

// the precise eraser cuts a stroke in two
{
  await page.evaluate(() => { window.paigares.prefs.eraser.mode = 'precise'; window.paigares.sheet.eraserMode = 'precise'; });
  // in the empty space under the notes on page 1 (an endless page ends 700 units below its content)
  const y0 = await page.evaluate(() => Math.round(window.paigares.sheet.layout[0].h - 350));
  await page.evaluate(y0 => { const s = window.paigares.sheet; s.view.y = y0 - s.h / s.s / 2; s.clampView(); s.redraw(); }, y0);
  const long = []; for (let x = 100; x <= 700; x += 5) long.push([x, y0]);
  await write([long]);
  const n0 = await nStrokes();
  await page.click('[data-tool=eraser]');
  await write([[[400, y0 - 30], [400, y0], [400, y0 + 30]]]);
  const parts = await page.evaluate(y0 => window.paigares.S.nb.pages[0].strokes.filter(s => Math.abs(s.pts[0][1] - y0) < 1 && s.pts.length > 2).map(s => [s.pts[0][0], s.pts.at(-1)[0]]), y0);
  if (parts.length !== 2 || !(parts[0][1] < 400 && parts[1][0] > 400)) fail('precise eraser: ' + JSON.stringify(parts)); else log('ok: precise eraser split the stroke', JSON.stringify(parts));
  await page.evaluate(() => { const k = window.paigares; k.sheet.undo(); k.sheet.undo(); k.prefs.eraser.mode = 'stroke'; k.sheet.eraserMode = 'stroke'; });
  if ((await nStrokes()) !== n0 - 1) fail('undo after precise eraser');
  await page.click('[data-tool=pen]');
}

// a second page (A4): writing there ends up in the document after page one
{
  await page.evaluate(() => { const b = document.querySelector('.addpage'); if (b) b.click(); else window.paigares.sheet.cb.addPage(); });
  await page.waitForTimeout(300);
  const pages = await page.evaluate(() => window.paigares.S.nb.pages.map(p => p.format));
  const pen2 = new Pen(5);
  P.textPage(pen2, 60);
  await write(strokesOf(pen2).slice(0, 40), 1);
  log('page 2 read in', await waitRead(), 's');
  const cur = await page.evaluate(() => window.paigares.S.nb.pages.indexOf(window.paigares.S.cur));
  const n2 = await page.evaluate(() => window.paigares.S.nb.pages[1].strokes.length);
  if (pages.length !== 2 || n2 < 30 || cur !== 1) fail(`second page: ${JSON.stringify({ pages, n2, cur })}`); else log('ok: second page', pages[1], n2, 'strokes, current page 2');
}

await page.evaluate(() => window.paigares.sheet.scrollToPage(0));
await page.waitForTimeout(300);

// 4. select a unit, correct a reading, set a type
await page.click('.mark.t-text >> nth=0');
await page.waitForSelector('#editor:not([hidden]) .piece input');
await page.screenshot({ path: `${OUT}/e2e-2-editor.png` });
const inp = page.locator('#editor .piece input').first();
await inp.fill('Endliche Automaten (DFA)');
await page.waitForTimeout(500);
if (!/\\section\{Endliche Automaten \(DFA\)\}/.test(await body())) fail('correction did not reach the LaTeX'); else log('ok: correction');
await page.keyboard.press('Escape');

// 5. saved? reload and compare; PDF
await page.evaluate(() => window.paigares.save());
await page.waitForTimeout(800);
const n1 = await nStrokes();
await page.reload();
await page.waitForFunction(() => window.paigares?.S.nb);
await page.waitForTimeout(800);
if ((await nStrokes()) !== n1) fail('strokes not saved'); else log('ok: saved and reloaded,', n1, 'strokes');
if (/wird gelesen/.test(await body())) fail('readings not saved'); else log('ok: readings saved');
await page.click('[data-tab=pdf]');
await page.waitForFunction(() => /ready|error/.test(document.querySelector('#pdfstate').textContent), null, { timeout: 120000 });
const pdfState = await page.textContent('#pdfstate');
if (!/ready/.test(pdfState)) fail('PDF: ' + (await page.textContent('#pdflog'))); else log('ok: PDF', pdfState);
await page.waitForTimeout(1500);
await page.screenshot({ path: `${OUT}/e2e-3-pdf.png` });

// 6. search: finds the heading even when the query has a typo
{
  await page.keyboard.press('Control+f');
  await page.fill('#q', 'Atomaten');
  await page.waitForSelector('#hits .hit, #hits .nohits', { timeout: 10000 });
  const hits = await page.$$eval('#hits .hit', hs => hs.map(h => h.textContent));
  if (!hits.some(h => /Automaten/.test(h))) fail('search: ' + JSON.stringify(hits)); else log('ok: search found', hits.length, 'hits');
  await page.click('#hits .hit');
  await page.keyboard.press('Escape');
}

// 7. a PDF goes in as pages to write on; the handwriting comes out as an A4 PDF with it
{
  const pdf = await page.evaluate(async slug => { const r = await fetch(`/api/notebooks/${slug}/pdf`); return [...new Uint8Array(await r.arrayBuffer())]; }, slug);
  const n0 = await page.evaluate(() => window.paigares.S.nb.pages.length);
  await page.setInputFiles('#pdfInput', { name: 'slides.pdf', mimeType: 'application/pdf', buffer: Buffer.from(pdf) });
  await page.waitForFunction(n0 => window.paigares.S.nb.pages.length > n0, n0, { timeout: 30000 });
  const bgp = await page.evaluate(() => window.paigares.S.nb.pages.filter(p => p.bg).map(p => ({ ix: window.paigares.S.nb.pages.indexOf(p), latex: p.latex, lines: (p.bgIndex || []).length })));
  log('imported', bgp.length, 'PDF pages', JSON.stringify(bgp[0]));
  const ixPdf = bgp[0].ix;
  await page.waitForTimeout(1500);
  const before3 = await body();
  await write([[[300, 200], [340, 240], [380, 200], [420, 240]]], ixPdf);
  await page.waitForTimeout(800);
  if ((await body()) !== before3) fail('writing on a PDF page changed the LaTeX'); else log('ok: note on the PDF page, LaTeX unchanged');
  await page.screenshot({ path: `${OUT}/e2e-4-pdfpage.png` });
  await page.click('#makeInkPdf');
  await page.waitForFunction(() => /Handwriting PDF (ready|failed)/.test(document.querySelector('#pdfstate').textContent), null, { timeout: 60000 });
  const st = await page.textContent('#pdfstate');
  if (!/ready/.test(st)) fail(st); else log('ok:', st);
  await page.waitForTimeout(1500);
  await page.screenshot({ path: `${OUT}/e2e-5-inkpdf.png` });
}
await page.evaluate(() => window.paigares.save());
await page.waitForTimeout(800);

if (errors.length) fail('console errors:\n' + errors.join('\n'));
await browser.close();
log(process.exitCode ? 'FAILED' : 'all good');
