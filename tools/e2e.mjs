// End-to-end run of the app in headless Chromium: write synthetic handwriting with a simulated pen,
// let the real models read it, then try scratch-out, eraser, lasso, undo, saving and the PDF.
//   python3 kladde.py --no-window --port 8790 &   then   node tools/e2e.mjs [http://127.0.0.1:8790] [outdir]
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
  const r = await fetch('/api/notebooks', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title: 'E2E Test ' + Date.now() }) });
  return (await r.json()).slug;
});
await page.goto(`${BASE}/#/n/${slug}`);
await page.waitForFunction(() => window.kladde?.S.nb && window.kladde.sheet.w > 0);

// write with a simulated pen: pointer events with pointerType "pen" and pressure, like a stylus
async function write(strokes) {
  await page.evaluate(async strokes => {
    const { sheet } = window.kladde;
    const el = sheet.root, r = el.getBoundingClientRect();
    const X = x => r.left + 14 + (x - sheet.view.x) * sheet.s, Y = y => r.top + (y - sheet.view.y) * sheet.s;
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
  }, strokes);
}
const strokesOf = pen => pen.strokes.map(s => s.pts.map(p => [p[0], p[1]]));
const waitRead = async (ms = 240000) => {
  const t0 = Date.now();
  await page.waitForTimeout(1200);
  await page.waitForFunction(() => {
    const k = window.kladde;
    return k.reader.busy === 0 && !document.querySelector('.mark.s-reading');
  }, null, { timeout: ms, polling: 500 });
  return ((Date.now() - t0) / 1000).toFixed(1);
};
const body = () => page.evaluate(() => window.kladde.S.doc.body);
const nStrokes = () => page.evaluate(() => window.kladde.S.nb.pages[0].strokes.length);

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
  const u = window.kladde.S.doc.units.find(u => /frac/.test(u.latex));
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
  await page.evaluate(() => window.kladde.sheet.undo());
  await page.waitForTimeout(200);
  if ((await nStrokes()) !== before) fail('undo did not bring them back');
  else log('ok: undo brought them back');
}

// 3. the eraser takes one stroke, the lasso moves the table
await page.click('[data-tool=eraser]');
const victim = await page.evaluate(() => window.kladde.S.nb.pages[0].strokes.at(-1).pts[0]);
await write([[victim, [victim[0] + 2, victim[1] + 2]]]);
if ((await nStrokes()) !== before - 1) fail('eraser'); else log('ok: eraser');
await page.evaluate(() => window.kladde.sheet.undo());
await page.click('[data-tool=lasso]');
const tbl = await page.evaluate(() => window.kladde.S.doc.units.find(u => u.type === 'table').box);
const [a, bb, c, d] = [tbl[0] - 15, tbl[1] - 15, tbl[2] + 15, tbl[3] + 15];
const loop = [];
for (let t = 0; t <= 1; t += 0.05) loop.push([a + (c - a) * t, bb]);
for (let t = 0; t <= 1; t += 0.05) loop.push([c, bb + (d - bb) * t]);
for (let t = 0; t <= 1; t += 0.05) loop.push([c - (c - a) * t, d]);
for (let t = 0; t <= 1; t += 0.05) loop.push([a, d - (d - bb) * t]);
await write([loop]);
const nsel = await page.evaluate(() => window.kladde.sheet.sel?.size || 0);
log('lasso selected', nsel);
const mid = [(tbl[0] + tbl[2]) / 2, (tbl[1] + tbl[3]) / 2];
await write([[mid, [mid[0] + 100, mid[1]], [mid[0] + 200, mid[1]]]]);
await page.waitForFunction(x0 => (window.kladde.S.doc.units.find(u => u.type === 'table')?.box[0] ?? x0) !== x0, tbl[0], { timeout: 5000 }).catch(() => {});
const tbl2 = await page.evaluate(() => window.kladde.S.doc.units.find(u => u.type === 'table')?.box);
if (!tbl2 || Math.abs(tbl2[0] - tbl[0] - 200) > 2) fail(`lasso move: ${tbl} -> ${tbl2}`); else log('ok: lasso moved the table, readings kept:', !/wird gelesen/.test(await body()));
await page.click('[data-tool=pen]');

// 4. select a unit, correct a reading, set a type
await page.click('.mark.t-text');
await page.waitForSelector('#editor:not([hidden]) .piece input');
await page.screenshot({ path: `${OUT}/e2e-2-editor.png` });
const inp = page.locator('#editor .piece input').first();
await inp.fill('Endliche Automaten (DFA)');
await page.waitForTimeout(500);
if (!/\\section\{Endliche Automaten \(DFA\)\}/.test(await body())) fail('correction did not reach the LaTeX'); else log('ok: correction');
await page.keyboard.press('Escape');

// 5. saved? reload and compare; PDF
await page.evaluate(() => window.kladde.save());
await page.waitForTimeout(800);
const n1 = await nStrokes();
await page.reload();
await page.waitForFunction(() => window.kladde?.S.nb);
await page.waitForTimeout(800);
if ((await nStrokes()) !== n1) fail('strokes not saved'); else log('ok: saved and reloaded,', n1, 'strokes');
if (/wird gelesen/.test(await body())) fail('readings not saved'); else log('ok: readings saved');
await page.click('[data-tab=pdf]');
await page.waitForFunction(() => /fertig|Fehler/.test(document.querySelector('#pdfstate').textContent), null, { timeout: 120000 });
const pdfState = await page.textContent('#pdfstate');
if (!/fertig/.test(pdfState)) fail('PDF: ' + (await page.textContent('#pdflog'))); else log('ok: PDF', pdfState);
await page.waitForTimeout(1500);
await page.screenshot({ path: `${OUT}/e2e-3-pdf.png` });
await page.click('[data-tab=preview]');
if (errors.length) fail('console errors:\n' + errors.join('\n'));
await browser.close();
log(process.exitCode ? 'FAILED' : 'all good');
