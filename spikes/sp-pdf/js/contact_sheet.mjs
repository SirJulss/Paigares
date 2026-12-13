// Builds contact-sheet/index.html: for each sampled formula, KaTeX 0.19.1 (HTML) next to Typst 0.15.1
// SVGs from the own converter and from MiTeX 0.2.4 (patched scope). The page computes a coarse
// automatic check on load (non-empty output, aspect ratio within a factor of 1.5 of KaTeX's) and
// exposes it as window.__coarse; measure_sheet.mjs reads it with headless Chromium.
// Usage: node contact_sheet.mjs <sp-pdf dir> <formulas out dir>
import fs from 'node:fs';
import path from 'node:path';
import katex from 'katex';

const root = process.argv[2];
const fout = process.argv[3];
const sheet = path.join(root, 'contact-sheet');
const safe = (id) => id.replace(/[^A-Za-z0-9_.-]/g, '_');
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const corpus = new Map(fs.readFileSync(path.join(root, 'corpus/corpus.jsonl'), 'utf8').trim().split('\n').map((l) => JSON.parse(l)).map((r) => [r.id, r]));
const sample = JSON.parse(fs.readFileSync(path.join(root, 'out/sample_ids.json'), 'utf8'));
const results = new Map();
for (const l of fs.readFileSync(path.join(fout, 'results.jsonl'), 'utf8').trim().split('\n')) {
  const r = JSON.parse(l);
  results.set(`${r.id}|${r.variant}`, r);
}

// KaTeX assets next to the page.
const kdist = path.join(path.dirname(new URL(import.meta.resolve('katex')).pathname), '..', 'dist');
const kdir = fs.existsSync(path.join(kdist, 'katex.min.css')) ? kdist : path.join(path.dirname(new URL(import.meta.resolve('katex/package.json')).pathname), 'dist');
fs.mkdirSync(path.join(sheet, 'katex', 'fonts'), { recursive: true });
fs.copyFileSync(path.join(kdir, 'katex.min.css'), path.join(sheet, 'katex', 'katex.min.css'));
for (const f of fs.readdirSync(path.join(kdir, 'fonts'))) fs.copyFileSync(path.join(kdir, 'fonts', f), path.join(sheet, 'katex', 'fonts', f));
fs.copyFileSync(path.join(path.dirname(kdir), 'LICENSE'), path.join(sheet, 'katex', 'LICENSE'));

const variants = [['own', 'Typst 0.15.1, own converter'], ['clean', 'Typst 0.15.1, MiTeX 0.2.4 (patched scope)']];
for (const [v] of variants) fs.mkdirSync(path.join(sheet, 'svg', v), { recursive: true });

const rows = [];
let n = 0;
for (const id of sample) {
  n++;
  const c = corpus.get(id);
  const kh = katex.renderToString(c.latex, { displayMode: c.display, throwOnError: true, trust: false, maxExpand: 1000, maxSize: 20, strict: 'ignore', output: 'html' });
  const cells = [];
  for (const [v] of variants) {
    const r = results.get(`${id}|${v}`);
    const src = path.join(fout, 'svg', v, `${id}.svg`);
    if (r && r.compile_ok && fs.existsSync(src)) {
      fs.copyFileSync(src, path.join(sheet, 'svg', v, `${safe(id)}.svg`));
      cells.push(`<td class="t" data-v="${v}" data-w="${r.width_pt.toFixed(2)}" data-h="${r.height_pt.toFixed(2)}" data-glyphs="${r.svg_has_glyphs}"><img src="svg/${v}/${safe(id)}.svg" alt="Typst output"></td>`);
    } else {
      const why = r ? (r.convert_error || r.compile_error || 'no output') : 'not run';
      cells.push(`<td class="t fail" data-v="${v}"><span class="err">${esc(why)}</span></td>`);
    }
  }
  rows.push(`<tr id="${safe(id)}"><td class="n">${n}</td><td class="src"><b>${esc(id)}</b> ${c.display ? 'display' : 'inline'}<pre>${esc(c.latex)}</pre></td><td class="k">${kh}</td>${cells.join('')}<td class="flag"></td><td class="own-check"><label><input type="checkbox" data-id="${esc(id)}"> differs</label></td></tr>`);
}

const html = `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<title>SP-PDF contact sheet: KaTeX vs Typst (${sample.length} formulas)</title>
<link rel="stylesheet" href="katex/katex.min.css">
<style>
 body { font: 14px/1.4 system-ui, sans-serif; margin: 16px; color: #111; background: #fff; }
 h1 { font-size: 18px; } p.note { max-width: 70em; }
 table { border-collapse: collapse; }
 td, th { border: 1px solid #ccc; padding: 6px 8px; vertical-align: middle; }
 th { background: #f3f3f3; position: sticky; top: 0; z-index: 1; }
 td.src { max-width: 24em; font-size: 12px; } td.src pre { white-space: pre-wrap; word-break: break-all; margin: 4px 0 0; font-size: 11px; }
 td.k .katex { font-size: 16px; } td.k .katex-display { margin: 0; }
 td.n { color: #888; font-size: 12px; }
 td.fail { background: #fde8e8; } .err { font-size: 11px; color: #a00; }
 td.flag { font-size: 12px; min-width: 9em; } tr.warn td.flag { background: #fff4d6; } tr.bad td.flag { background: #fde8e8; }
 img { display: block; }
 #owner { position: sticky; top: 0; background: #eef5ff; border: 1px solid #9bc; padding: 8px 12px; margin: 8px 0; z-index: 2; }
 td.own-check { white-space: nowrap; font-size: 12px; } tr.marked td.own-check { background: #fde8e8; }
</style></head><body>
<h1>SP-PDF contact sheet: KaTeX 0.19.1 vs Typst 0.15.1 (${sample.length} randomly sampled formulas)</h1>
<p class="note">Sample: ${sample.length} of the KaTeX-accepted formulas, drawn with seed 20261213 (out/sample_ids.json).
Typst renders at 12 pt with New Computer Modern Math; KaTeX is scaled to the same 12 pt (16 px). The flag column is a
coarse automatic check only: a formula is flagged when an output is missing or empty, or when the Typst box's aspect ratio
differs from KaTeX's by more than a factor of 1.5. It cannot judge visual equality; please skim every row.
Known differences that are not errors: Typst does not number <code>align</code>/<code>equation</code> rows, puts a
<code>\tag</code> 2&nbsp;em after the formula instead of at the right margin, and uses New Computer Modern glyphs where KaTeX
uses its own font (slightly different shapes and spacing).</p>
<div id="owner">Your check (stored in this browser only): tick <b>differs</b> when the <b>own converter</b> column does not
show the same formula as KaTeX. Marked: <b id="nmarked">0</b> of ${sample.length}; the gate (&ge; 98&nbsp;% match) allows at most
${Math.floor(sample.length * 0.02)}. <button id="copy">Copy marked IDs</button> <button id="clear">Clear</button></div>
<table><thead><tr><th>#</th><th>formula</th><th>KaTeX 0.19.1</th>${variants.map(([, t]) => `<th>${t}</th>`).join('')}<th>coarse check</th><th>your check</th></tr></thead>
<tbody>
${rows.join('\n')}
</tbody></table>
<script>
const KEY = 'sp-pdf-contact-sheet-v1';
function loadMarks() { try { return new Set(JSON.parse(localStorage.getItem(KEY) || '[]')); } catch { return new Set(); } }
function saveMarks(m) { try { localStorage.setItem(KEY, JSON.stringify([...m])); } catch {} }
function syncMarks() {
  const m = loadMarks();
  for (const cb of document.querySelectorAll('td.own-check input')) {
    cb.checked = m.has(cb.dataset.id);
    cb.closest('tr').classList.toggle('marked', cb.checked);
  }
  document.getElementById('nmarked').textContent = m.size;
}
document.addEventListener('change', (e) => {
  if (!e.target.matches('td.own-check input')) return;
  const m = loadMarks();
  if (e.target.checked) m.add(e.target.dataset.id); else m.delete(e.target.dataset.id);
  saveMarks(m); syncMarks();
});
document.addEventListener('click', (e) => {
  if (e.target.id === 'copy') navigator.clipboard.writeText([...loadMarks()].join('\\n'));
  if (e.target.id === 'clear') { saveMarks(new Set()); syncMarks(); }
});
window.addEventListener('load', async () => {
  syncMarks();
  await document.fonts.ready;
  const out = [];
  for (const tr of document.querySelectorAll('tbody tr')) {
    const k = tr.querySelector('td.k .katex-html');
    let kb = null;
    if (k) {
      let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9;
      for (const el of k.querySelectorAll('.katex-base, .base, .katex-tag, .tag')) {
        const b = el.getBoundingClientRect();
        if (b.width === 0 && b.height === 0) continue;
        x0 = Math.min(x0, b.left); y0 = Math.min(y0, b.top); x1 = Math.max(x1, b.right); y1 = Math.max(y1, b.bottom);
      }
      if (x1 > x0) kb = { w: (x1 - x0) * 0.75, h: (y1 - y0) * 0.75 };
    }
    const rec = { id: tr.querySelector('td.src b').textContent, katex: kb, variants: {} };
    const notes = [];
    let level = 0;
    if (!kb || kb.w <= 0 || kb.h <= 0) { notes.push('KaTeX box empty'); level = 2; }
    for (const td of tr.querySelectorAll('td.t')) {
      const v = td.dataset.v;
      if (td.classList.contains('fail')) { rec.variants[v] = { ok: false }; if (v === 'own') { notes.push('own: no output'); level = 2; } continue; }
      const w = parseFloat(td.dataset.w), h = parseFloat(td.dataset.h);
      const glyphs = td.dataset.glyphs === 'true';
      const r = { ok: true, w, h, glyphs };
      if (kb && w > 0 && h > 0) { r.ratio = (w / h) / (kb.w / kb.h); r.wratio = w / kb.w; }
      rec.variants[v] = r;
      if (v === 'own') {
        if (!glyphs || !(w > 0 && h > 0)) { notes.push('own: empty'); level = 2; }
        else if (r.ratio && (r.ratio > 1.5 || r.ratio < 1 / 1.5)) { notes.push('own: aspect x' + r.ratio.toFixed(2)); level = Math.max(level, 1); }
      }
    }
    if (rec.variants.clean && rec.variants.clean.ratio && (rec.variants.clean.ratio > 1.5 || rec.variants.clean.ratio < 1 / 1.5)) notes.push('MiTeX: aspect x' + rec.variants.clean.ratio.toFixed(2));
    rec.notes = notes; rec.level = level;
    tr.querySelector('td.flag').textContent = notes.length ? notes.join('; ') : 'ok';
    if (level === 1) tr.classList.add('warn'); if (level === 2) tr.classList.add('bad');
    out.push(rec);
  }
  window.__coarse = out;
});
</script>
</body></html>
`;
fs.writeFileSync(path.join(sheet, 'index.html'), html);
console.log(`wrote ${path.join(sheet, 'index.html')} with ${sample.length} rows`);
