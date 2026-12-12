// Build static/example.json: the demo page as a notebook, with the readings filled in, so the example
// shows the whole way from strokes to LaTeX even before the models are installed.
//   node tools/make_example.mjs
import fs from 'node:fs';
import { analyze } from '../static/js/analysis.js';
import * as P from './demo_pages.mjs';

const READ = {
  lines: ['Finite automata', 'Every DFA is a 5-tuple of', 'states, symbols and transitions.', 'finite set $Q$', 'alphabet $\\Sigma$', 'start state $q_0 \\in Q$', '$\\delta(q,a) = p$', '$\\frac{n+1}{2n}$'],
  cells: { 3: ['$a$', '$b$', '$y$', '0', '0', '0', '0', '1', '1', '1', '0', '1', '1', '1', '0'], 2: ['$n$', '$T(n)$', '1', '1', '2', '3', '4', '7'] },
  labels: ['$q_0$', '$q_1$', '$a$', '$b$', '$b$', '$x$', '$y$'],
};

const { strokes } = P.fullPage(7, 'en');
const { units } = analyze(strokes);
const results = {};
let li = 0, la = 0;
const at = Date.parse('2026-12-12T10:00:00Z');
const put = (key, latex) => (results[key] = { latex, model: 'text', at });
for (const u of units) {
  if (u.type === 'text') for (const l of u.lines) put(l.key, READ.lines[li++] ?? '');
  if (u.type === 'table') for (const c of u.cells) put(c.key, (READ.cells[u.ncol] || [])[c.r * u.ncol + c.c] ?? '');
  const lab = l => l && put(l.key, READ.labels[la++] ?? '');
  if (u.type === 'graph') { u.nodes.forEach(n => lab(n.label)); u.edges.forEach(e => lab(e.label)); u.labels.forEach(lab); }
  if (u.type === 'sketch') u.labels.forEach(lab);
}
const r = v => Math.round(v * 10) / 10;
const nb = {
  version: 1,
  title: 'Example: theoretical computer science',
  settings: { lang: 'en', tableStyle: 'booktabs', pixel: false },
  nextId: Math.max(...strokes.map(s => s.id)) + 1,
  pages: [{
    id: 'p1', title: '',
    strokes: strokes.map(s => ({ id: s.id, pts: s.pts.map(p => [r(p[0]), r(p[1]), 0.55]), t: at })),
    results, overrides: {}, unitTypes: [],
  }],
};
fs.writeFileSync(new URL('../static/example.json', import.meta.url), JSON.stringify(nb));
console.log('static/example.json:', strokes.length, 'strokes,', Object.keys(results).length, 'readings');
