// Screenshots for the README: a sample notebook (the example page with highlighter, a lecture slide with
// notes on it), dark mode with the page overview, the pen popover and the home screen.
// Start Paigares with an empty data folder first, and build the slides once:
//   latexmk -pdf tools/screenshot-slides.tex
//   paigares --no-window --data /tmp/paigares-shots &
//   node tools/screenshots.mjs http://127.0.0.1:8765 docs/screenshots screenshot-slides.pdf
import { createRequire } from 'node:module';
import fs from 'node:fs';
import { Pen, textWidth } from './synth.mjs';
import { analyze } from '../static/js/analysis.js';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const [BASE = 'http://127.0.0.1:8765', OUT = 'docs/screenshots', PDF = 'screenshot-slides.pdf'] = process.argv.slice(2);
fs.mkdirSync(OUT, { recursive: true });
const log = (...a) => console.log(...a);
const T0 = Date.parse('2026-12-01T09:00:00Z');

async function api(method, path, body) {
  const r = await fetch(BASE + path, { method, headers: { 'Content-Type': 'application/json', Origin: BASE }, body: body && JSON.stringify(body) });
  if (!r.ok) throw new Error(`${method} ${path}: ${r.status} ${await r.text()}`);
  return r.json();
}
// strokes from a Pen, with a tool and color
const styled = (pen, extra) => pen.strokes.map((s, i) => ({ ...s, t: T0 + i * 40, ...extra }));
// handwriting with roomier gaps between words (the script font joins letters, so words run together)
function words(pen, str, x, y, scale) {
  for (const w of str.split(" ")) x = pen.text(w, x, y, { scale }) + 16 * scale;
  return x;
}
const marker = (id, x0, x1, y, color = '#f5d33f') => {
  const pts = [];
  for (let x = x0; x <= x1; x += 6) pts.push([x, y + Math.sin(x / 40) * 1.2, 0.5]);
  return { id, pts, t: T0, tool: 'marker', color };
};

// 1. a few notebooks for the home screen
const others = [
  ['Linear algebra', '#3b6fb6', 14], ['Algorithms and data structures', '#b3413a', 22], ['Operating systems', '#c27c1a', 9],
  ['Databases', '#2f8a57', 6], ['Discrete mathematics', '#7a3db0', 17],
];
for (const [title, color, n] of others) {
  const pages = Array.from({ length: n }, (_, i) => {
    const pen = new Pen(i + title.length);
    pen.text(title, 80, 60, { scale: 2.6 });
    return { id: 'p' + (i + 1), format: 'a4', paper: 'grid', strokes: styled(pen) };
  });
  await api('POST', '/api/notebooks', { title, notebook: { title, settings: { color, lang: 'en', paper: 'grid', format: 'a4' }, nextId: 100000, pages } });
}

// 2. the main notebook: the example page, with highlighter over the heading and two list items
const ex = await (await fetch(BASE + '/example.json')).json();
const p1 = structuredClone(ex.pages[0]);
let id = ex.nextId;
const { units } = analyze(p1.strokes);
const head = units[0].box;
p1.strokes.push(marker(id++, head[0] - 6, head[2] + 6, (head[1] + head[3]) / 2 + 4));
const list = units.find(u => u !== units[0] && u.lines?.length >= 4);
if (list) { const b = list.lines[3].box; p1.strokes.push(marker(id++, b[0] - 4, b[2] + 4, (b[1] + b[3]) / 2 + 2, '#86df7a')); }
p1.format = 'endless'; // the example runs longer than A4
p1.paper = 'grid';
const title = 'Theoretical computer science';
const nb = await api('POST', '/api/notebooks', { title, notebook: { title, settings: { color: '#2f6f6a', lang: 'en', paper: 'grid', format: 'a4', author: '' }, nextId: id, pages: [p1] } });
const slug = nb.slug;
log('notebook', slug);

const browser = await chromium.launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', e => errors.push(e.message));
const prefs = p => page.evaluate(p => localStorage.setItem('paigares.prefs', JSON.stringify({ ...JSON.parse(localStorage.getItem('paigares.prefs') || '{}'), ...p })), p);
const open = async () => {
  await page.goto(`${BASE}/#/n/${slug}`);
  await page.reload();
  await page.waitForFunction(() => window.paigares?.S.nb && window.paigares.sheet.w > 0);
  await page.waitForTimeout(1200);
};
const settle = async () => {
  await page.waitForFunction(() => !document.querySelector('.mark.s-reading') && !document.querySelector('#toast:not([hidden])'), null, { timeout: 60000 }).catch(() => {});
  await page.waitForTimeout(800);
};

// 3. import the slides after page 1, then write on them (through the API, then reload)
await page.goto(BASE + '/');
await prefs({ theme: 'light', showPreview: true, drawer: false, tool: 'pen', split: 0.56 });
await open();
await page.setInputFiles('#pdfInput', { name: 'lecture-04.pdf', mimeType: 'application/pdf', buffer: fs.readFileSync(PDF) });
await page.waitForFunction(() => window.paigares.S.nb.pages.filter(p => p.bg).length === 2, null, { timeout: 30000 });
await page.waitForTimeout(1500);
let got = await api('GET', `/api/notebooks/${slug}`);
const [s1, s2] = got.pages.filter(p => p.bg);
{
  const line = t => (s1.bgIndex || []).find(l => l.t.includes(t))?.bb;
  const tf = line('transition function');
  if (tf) s1.strokes.push(marker(id++, tf[0] - 4, tf[2] + 4, (tf[1] + tf[3]) / 2 + 2));
  // in the free space left of the automaton (slide units: the page is 1000 wide, 750 high)
  const pen = new Pen(31, id);
  const e1 = words(pen, 'start state:', 50, 470, 1.7);
  words(pen, 'arrow from outside', 50, 520, 1.5);
  pen.arrow(e1 + 8, 492, 316, 548, { bend: -14, size: 11 });
  id = pen.id;
  s1.strokes.push(...styled(pen, { tool: 'ball', color: '#2453b8' }));
}
{
  const reg = (s2.bgIndex || []).find(l => /regular/.test(l.t))?.bb || [300, 560, 700, 590];
  const pen = new Pen(41, id);
  pen.line(reg[0], reg[3] + 6, reg[2], reg[3] + 8, { wobble: 0.8 });
  words(pen, 'exam!', reg[2] + 30, reg[1] - 10, 2.2);
  id = pen.id;
  s2.strokes.push(...styled(pen, { tool: 'ball', color: '#c22f2f' }));
}
await api('PUT', `/api/notebooks/${slug}`, { rev: got.rev, meta: { title: got.title, settings: got.settings, nextId: id }, order: got.pages.map(p => p.id), pages: { [s1.id]: s1, [s2.id]: s2 } });

// 4. the shots
await open();
await settle();
await page.screenshot({ path: `${OUT}/notebook.png` });
log('notebook.png');

await prefs({ showPreview: false });
await open();
await page.evaluate(() => {
  const k = window.paigares, s = k.sheet, L = s.layout.find(l => l.page.bg);
  s.zoomBy((s.h - 60) / (L.h * s.s)); // the whole slide on screen
  s.view.y = L.top - 30 / s.s;
  s.clampView();
  s.redraw();
});
await settle();
await page.screenshot({ path: `${OUT}/pdf.png` });
log('pdf.png');

await prefs({ theme: 'dark', showPreview: true, drawer: true });
await open();
await settle();
await page.waitForTimeout(1500); // thumbnails render in idle time
await page.screenshot({ path: `${OUT}/dark.png` });
log('dark.png');

await prefs({ theme: 'light', drawer: false });
await open();
if (!(await page.$eval('[data-tool=pen]', b => b.classList.contains('on')))) await page.click('[data-tool=pen]');
await page.click('.brushbar .state.color');
await page.waitForSelector('#brushpop:not([hidden])');
await page.waitForTimeout(300);
const pop = await page.$eval('#brushpop', el => ({ x: 0, y: 0, width: 1280, height: Math.min(800, el.getBoundingClientRect().bottom + 60) }));
await page.screenshot({ path: `${OUT}/pens.png`, clip: pop });
log('pens.png');

await page.goto(BASE + '/#/');
await page.waitForTimeout(1500);
await page.screenshot({ path: `${OUT}/home.png` });
log('home.png');

if (errors.length) console.log('page errors:', errors);
await browser.close();
