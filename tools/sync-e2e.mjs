// Two devices writing in the same notebook, through a home server, in headless Chromium.
// Both devices draw before they sync; afterwards both windows must show every stroke, without a
// question to the user, including a stroke drawn while the other device's change arrived.
//   paigares --hub --port 8800 &  paigares --port 8801 --data A &  paigares --port 8802 --data B &
//   (pair A and B with the hub)   node tools/sync-e2e.mjs http://127.0.0.1:8801 http://127.0.0.1:8802
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const [A, B] = [process.argv[2] || 'http://127.0.0.1:8801', process.argv[3] || 'http://127.0.0.1:8802'];
const log = (...a) => console.log(new Date().toISOString().slice(11, 19), ...a);
const fail = msg => { console.error('FAIL:', msg); process.exitCode = 1; };

const api = async (base, method, path, body) => {
  const r = await fetch(base + path, { method, headers: body ? { 'Content-Type': 'application/json' } : {}, body: body && JSON.stringify(body) });
  const v = await r.json();
  if (!r.ok) throw new Error(`${method} ${path}: ${v.error}`);
  return v;
};
const syncNow = base => api(base, 'POST', '/api/sync/now');

const browser = await chromium.launch();
async function open(base, slug) {
  const page = await browser.newPage({ viewport: { width: 1200, height: 900 }, deviceScaleFactor: 1 });
  page.on('dialog', d => { fail(`${base} asked: ${d.message()}`); d.dismiss(); });
  page.on('pageerror', e => fail(`${base}: ${e.message}`));
  await page.goto(`${base}/#/n/${slug}`);
  await page.waitForFunction(() => window.paigares?.S.nb && window.paigares.sheet.w > 0);
  return page;
}
// one short pen stroke at (x, y) on page 1
const draw = (page, x, y) => page.evaluate(([x, y]) => {
  const { sheet } = window.paigares;
  const el = sheet.root, r = el.getBoundingClientRect();
  const X = v => r.left + 16 + (v - sheet.view.x) * sheet.s, Y = v => r.top + (sheet.layout[0].top + v - sheet.view.y) * sheet.s;
  const fire = (type, p) => el.dispatchEvent(new PointerEvent(type, {
    pointerId: 7, pointerType: 'pen', isPrimary: true, bubbles: true, cancelable: true,
    clientX: X(p[0]), clientY: Y(p[1]), pressure: type === 'pointerup' ? 0 : 0.5, buttons: type === 'pointerup' ? 0 : 1, button: 0,
  }));
  const pts = Array.from({ length: 8 }, (_, i) => [x + i * 6, y + Math.sin(i) * 4]);
  fire('pointerdown', pts[0]);
  for (const p of pts.slice(1)) fire('pointermove', p);
  fire('pointerup', pts.at(-1));
}, [x, y]);
const ids = page => page.evaluate(() => window.paigares.S.nb.pages[0].strokes.map(s => s.id).sort((a, b) => a - b));
const saved = page => page.waitForFunction(() => !window.paigares.S.saving && !window.paigares.S.dirtyPages.size && !window.paigares.S.metaDirty, null, { timeout: 15000 });
const until = async (what, f, ms = 20000) => {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) { if (await f()) return true; await new Promise(r => setTimeout(r, 250)); }
  fail(what);
  return false;
};

const { slug } = await api(A, 'POST', '/api/notebooks', { title: 'Sync test ' + Date.now(), notebook: { title: 'Sync test', settings: { lang: 'en', format: 'a4', paper: 'grid' }, pages: [{ id: 'p1', format: 'a4', paper: 'grid', strokes: [] }] } });
await syncNow(A);
await syncNow(B);
const bSlug = (await api(B, 'GET', '/api/notebooks')).notebooks.find(n => n.title.startsWith('Sync test'))?.slug;
if (!bSlug) throw new Error('the notebook did not reach B');
const [pa, pb] = [await open(A, slug), await open(B, bSlug)];

// 1. both draw while not synced
await draw(pa, 60, 80);
await draw(pb, 60, 200);
await Promise.all([saved(pa), saved(pb)]);
const [a1, b1] = [await ids(pa), await ids(pb)];
log('A drew', a1, 'B drew', b1);
if (a1[0] % 1024 === b1[0] % 1024) fail('both devices picked ids from the same range');
await syncNow(A);
await syncNow(B);
await syncNow(A);
await until('A shows both strokes', async () => (await ids(pa)).length === 2);
await until('B shows both strokes', async () => (await ids(pb)).length === 2);
log('after sync: A', await ids(pa), 'B', await ids(pb));

// 2. B's stroke arrives at A while A is drawing: A's save meets a newer version and merges
await draw(pb, 200, 300);
await saved(pb);
await syncNow(B);
await syncNow(A); // A's files change under the open window
await draw(pa, 200, 400); // before A's window noticed
await until('A keeps its stroke and gets B\'s', async () => (await ids(pa)).length === 4 && await pa.evaluate(() => !window.paigares.S.dirtyPages.size));
await syncNow(A);
await syncNow(B);
await until('B gets A\'s stroke', async () => (await ids(pb)).length === 4);
const [fa, fb] = [await ids(pa), await ids(pb)];
log('final: A', fa, 'B', fb);
if (JSON.stringify(fa) !== JSON.stringify(fb)) fail('A and B differ');

// 3. what the servers hold matches the windows
const [sa, sb] = [await api(A, 'GET', `/api/notebooks/${slug}`), await api(B, 'GET', `/api/notebooks/${bSlug}`)];
const sid = nb => nb.pages[0].strokes.map(s => s.id).sort((a, b) => a - b);
if (JSON.stringify(sid(sa)) !== JSON.stringify(fa) || JSON.stringify(sid(sb)) !== JSON.stringify(fa)) fail('the saved notebooks differ from the windows');
await browser.close();
log(process.exitCode ? 'FAILED' : 'all good');
