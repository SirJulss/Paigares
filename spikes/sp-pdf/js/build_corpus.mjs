// Builds corpus/corpus.jsonl from the three parts and validates every formula with KaTeX 0.19.1.
// Usage: node build_corpus.mjs <sp-pdf dir>
//
// KaTeX options are the app's (architecture doc, security table): trust false, maxExpand 1000,
// maxSize 20, throwOnError true. strict stays at its default level ("warn"): warnings are recorded,
// they do not reject a formula. No custom macros (the app defines none), so screenshotter cases that
// need their own macros are rejected and counted as such.
import fs from 'node:fs';
import path from 'node:path';
import katex from 'katex';
import YAML from 'yaml';

const root = process.argv[2];
const out = path.join(root, 'corpus', 'corpus.jsonl');

function validate(tex, display) {
  const warnings = [];
  try {
    katex.renderToString(tex, {
      displayMode: display,
      throwOnError: true,
      trust: false,
      maxExpand: 1000,
      maxSize: 20,
      strict: (code, msg) => { warnings.push(`${code}: ${msg}`); return 'ignore'; },
      output: 'html',
    });
    return { katex_ok: true, katex_error: null, katex_warnings: warnings };
  } catch (e) {
    return { katex_ok: false, katex_error: String(e.message || e).split('\n')[0].slice(0, 300), katex_warnings: warnings };
  }
}

const recs = [];

// (a) KaTeX screenshotter cases, pinned commit 8000fbd4 (= katex@0.19.1 gitHead), MIT.
const ss = YAML.parse(fs.readFileSync(path.join(root, 'corpus/sources/katex-ss_data.yaml'), 'utf8'));
const ssSkipped = [];
for (const [key, val] of Object.entries(ss)) {
  const o = typeof val === 'string' ? { tex: val } : val;
  if (typeof o.tex !== 'string') { ssSkipped.push({ key, reason: 'no tex string' }); continue; }
  recs.push({
    id: `ss:${key}`,
    part: 'katex-ss',
    module: null,
    source: `KaTeX test/screenshotter/ss_data.yaml @ 8000fbd4e29cca2c0cb1e88b745af3ed2f436b66, key ${key}`,
    licence: 'MIT (KaTeX)',
    latex: o.tex,
    display: Boolean(o.display),
    ss_options: Object.fromEntries(Object.entries(o).filter(([k]) => !['tex', 'display'].includes(k)).map(([k, v]) => [k, typeof v === 'object' ? JSON.stringify(v) : v])),
  });
}

// (b) Paigares 0.3 fixtures and tests (MIT).
const k03 = JSON.parse(fs.readFileSync(path.join(root, 'corpus/sources/kladde-0.3.json'), 'utf8'));
k03.entries.forEach((e, i) => recs.push({
  id: `k03:${String(i + 1).padStart(3, '0')}`,
  part: 'kladde-0.3',
  module: null,
  source: `/home/user/kladde/${e.file}:${e.line}${e.derived ? ' (derived from a regex assertion)' : ''}${e.note ? ' — ' + e.note : ''}`,
  licence: 'MIT (Paigares 0.3)',
  latex: e.latex,
  display: e.display,
}));

// (c) own formulas written for this spike (CC0-1.0).
const own = YAML.parse(fs.readFileSync(path.join(root, 'corpus/own/formulas.yaml'), 'utf8'));
const perModule = {};
own.forEach((e) => {
  perModule[e.m] = (perModule[e.m] || 0) + 1;
  recs.push({
    id: `own:${e.m}-${String(perModule[e.m]).padStart(3, '0')}`,
    part: 'own',
    module: e.m,
    source: 'corpus/own/formulas.yaml (written for SP-PDF, 2026-12-13)',
    licence: 'CC0-1.0',
    latex: e.t,
    display: Boolean(e.d),
  });
});

const ids = new Set();
for (const r of recs) {
  if (ids.has(r.id)) throw new Error(`duplicate id ${r.id}`);
  ids.add(r.id);
  Object.assign(r, validate(r.latex, r.display));
}
fs.writeFileSync(out, recs.map((r) => JSON.stringify(r)).join('\n') + '\n');

const summary = {};
for (const r of recs) {
  const s = (summary[r.part] ||= { candidates: 0, katex_ok: 0, katex_rejected: 0, with_strict_warnings: 0 });
  s.candidates++;
  if (r.katex_ok) s.katex_ok++; else s.katex_rejected++;
  if (r.katex_ok && r.katex_warnings.length) s.with_strict_warnings++;
}
const ownByModule = {};
for (const r of recs.filter((r) => r.part === 'own')) {
  const s = (ownByModule[r.module] ||= { candidates: 0, katex_ok: 0 });
  s.candidates++;
  if (r.katex_ok) s.katex_ok++;
}
const report = { katex_version: katex.version, summary, ownByModule, ssSkipped,
  rejected: recs.filter((r) => !r.katex_ok).map((r) => ({ id: r.id, latex: r.latex.slice(0, 120), error: r.katex_error })) };
fs.writeFileSync(path.join(root, 'out', 'katex_validation.json'), JSON.stringify(report, null, 1));
console.log(JSON.stringify({ katex_version: katex.version, summary, ownByModule, ssSkipped: ssSkipped.length }, null, 1));
