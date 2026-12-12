import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { analyze } from '../static/js/analysis.js';
import { buildDocument, cleanLine, segments } from '../static/js/latex.js';
import * as P from '../tools/demo_pages.mjs';

// What a model would read for every piece of a page: text lines in order, cells by position, labels in order.
function fill(units, { lines = [], cells = {}, labels = [] }) {
  const res = {};
  let li = 0, la = 0;
  const lab = l => { if (l) res[l.key] = { latex: labels[la++] ?? '$z$' }; };
  for (const u of units) {
    if (u.type === 'text') for (const l of u.lines) res[l.key] = { latex: lines[li++] ?? 'Text' };
    if (u.type === 'table') for (const c of u.cells) res[c.key] = { latex: (cells[u.ncol] || [])[c.r * u.ncol + c.c] ?? '?' };
    if (u.type === 'graph') { u.nodes.forEach(n => lab(n.label)); u.edges.forEach(e => lab(e.label)); u.labels.forEach(lab); }
    if (u.type === 'sketch') u.labels.forEach(lab);
  }
  return res;
}
const READ = {
  lines: ['Endliche Automaten', 'Ein DFA ist ein 5-Tupel aus', 'Zuständen und Übergängen.', 'endliche Menge $Q$', 'Alphabet $\\Sigma$', 'Startzustand $q_0 \\in Q$', '$\\delta(q,a) = p$', '$\\frac{n+1}{2n}$'],
  cells: { 3: ['$a$', '$b$', '$y$', '0', '0', '0', '0', '1', '1', '1', '0', '1', '1', '1', '0'], 2: ['$n$', '$T(n)$', '1', '1', '2', '3', '4', '7'] },
  labels: ['$q_0$', '$q_1$', '$a$', '$b$', '$b$', '$x$', '$y$'],
};
// a text unit made by hand, to test how lines are read without drawing them
const textUnit = (lines, extra = {}) => ({
  type: 'text', key: 'P:t', frame: null, box: [0, 0, 500, 100], ...extra,
  lines: lines.map((l, i) => ({ key: `L:${i}`, box: [0, i * 40, 400, i * 40 + 30], heading: false, bullet: false, indent: 0, ...l })),
});
const build = (lines, extra, opt) => {
  const u = textUnit(lines.map(l => (typeof l === 'string' ? {} : l[1])), extra);
  const res = Object.fromEntries(lines.map((l, i) => [`L:${i}`, { latex: typeof l === 'string' ? l : l[0] }]));
  return buildDocument([u], res, opt).body;
};

test('full page: sections, lists, booktabs tables and TikZ drawings', () => {
  const { strokes } = P.fullPage(7);
  const { units } = analyze(strokes);
  const doc = buildDocument(units, fill(units, READ), { title: 'TI', lang: 'de' });
  const b = doc.body;
  assert.match(b, /^\\section\{Endliche Automaten\}/);
  assert.match(b, /Ein DFA ist ein 5-Tupel aus\nZuständen und Übergängen\./);
  assert.match(b, /\\begin\{itemize\}\n {2}\\item endliche Menge \$Q\$\n {2}\\item Alphabet \$\\Sigma\$/);
  assert.match(b, /\\\[\n {2}\\frac\{n\+1\}\{2n\}\n\\\]/);
  assert.match(b, /\\begin\{tabular\}\{@\{\}ccc@\{\}\}\n\\toprule\n\$a\$ & \$b\$ & \$y\$ \\\\\n\\midrule\n0 & 0 & 0 \\\\/);
  assert.equal((b.match(/\\bottomrule/g) || []).length, 2, 'two tables');
  assert.match(b, /\\node\[state, accepting\]/);
  assert.match(b, /\\node\[state, initial\]/);
  assert.match(b, /edge\[->, loop above\] node \{\$b\$\} \(\)/);
  assert.match(b, /edge\[->, bend left=15\]/);
  assert.match(b, /\\draw\[->\] \([\d.]+, -[\d.]+\) -- /, 'axes with arrow tips');
  assert.match(b, /plot\[smooth/, 'the parabola');
  assert.match(doc.tex, /\\usetikzlibrary\{arrows\.meta,automata\}/);
  assert.match(doc.tex, /\\usepackage\[ngerman\]\{babel\}/);
  assert.ok(doc.tex.trim().endsWith('\\end{document}'));
  for (const u of doc.units) assert.ok(u.html && u.html.length > 10, `${u.type} has a preview`);
  assert.equal(doc.units.length, units.length);
});

test('pieces not read yet are shown as pending, not as text', () => {
  const { pen } = P.tablePage();
  const { units } = analyze(pen.strokes);
  const doc = buildDocument(units, {});
  assert.match(doc.units[0].html, /class="pending"/);
  assert.doesNotMatch(doc.body, /undefined|null|NaN/);
  const t = build(['Erste Zeile', 'Zweite']);
  assert.match(t, /Erste Zeile/);
  const u = textUnit([{}, {}]);
  const half = buildDocument([u], { 'L:0': { latex: 'nur die erste' } }, { lang: 'de' });
  assert.match(half.body, /nur die erste\n% \(wird gelesen …\)/);
  assert.match(half.units[0].html, /pending/);
  const en = buildDocument([u], { 'L:0': { latex: 'only the first' } });
  assert.match(en.body, /only the first\n% \(being read …\)/, 'English is the default');
});

test('recognized text is made safe for LaTeX', () => {
  assert.equal(cleanLine('50% & a_b #1'), '50\\% \\& a\\_b \\#1');
  assert.equal(cleanLine('Laufzeit $O(n²)$ → gut'), 'Laufzeit $O(n^{2})$ $\\rightarrow$ gut');
  assert.equal(cleanLine('a $ $ b'), 'a b');
  assert.equal(cleanLine('$x ≤ y$'), '$x \\leq y$');
  assert.equal(cleanLine('$\\frac{a}{b$'), '$\\frac{a}{b}$', 'unbalanced braces are closed');
  assert.equal(cleanLine('```latex\n$x$\n```'), '$x$');
  assert.equal(cleanLine('kostet 5\\$'), 'kostet 5\\$');
  assert.deepEqual(segments('a \\(x\\) b'), [{ math: false, s: 'a ' }, { math: true, s: 'x' }, { math: false, s: ' b' }]);
});

test('headings: numbers set the level', () => {
  const b = build([['2 Graphen', { heading: true, big: true }], ['2.1 Bäume:', { heading: true, underline: 1 }], ['Text', {}]]);
  assert.match(b, /\\section\{Graphen\}\n\\subsection\{Bäume\}\nText/);
});

test('definitions, theorems and proofs become amsthm environments', () => {
  const b = build(['Def. (DFA): Ein DFA ist ein 5-Tupel', '$M = (Q, \\Sigma, \\delta, q_0, F)$', 'Satz: Jede reguläre Sprache ist kontextfrei.', 'Beweis: klar.']);
  assert.match(b, /\\begin\{definition\}\[DFA\]\nEin DFA ist ein 5-Tupel\n\\\[\n {2}M = \(Q, \\Sigma, \\delta, q_0, F\)\n\\\]\n\\end\{definition\}/);
  assert.match(b, /\\begin\{theorem\}\nJede reguläre Sprache ist kontextfrei\.\n\\end\{theorem\}/);
  assert.match(b, /\\begin\{proof\}\nklar\.\n\\end\{proof\}/);
  const u = textUnit([{}, {}]);
  const doc = buildDocument([u], { 'L:0': { latex: 'Definition: x' }, 'L:1': { latex: 'Lemma: y' } });
  assert.match(doc.tex, /\\theoremstyle\{plain\}\n\\newtheorem\{lemma\}\{Lemma\}\n\\theoremstyle\{definition\}\n\\newtheorem\{definition\}\{Definition\}/);
});

test('lists: dashes, numbers, arrows and nesting by indent', () => {
  const b = build(['- eins', '- zwei', ['- tief', { indent: 1 }], '1. erstens', '2) zweitens', '=> also']);
  assert.match(b, /\\begin\{itemize\}\n {2}\\item eins\n {2}\\item zwei\n\\begin\{itemize\}\n {2}\\item tief\n\\end\{itemize\}\n\\end\{itemize\}/);
  assert.match(b, /\\begin\{enumerate\}\n {2}\\item erstens\n {2}\\item zweitens\n\\end\{enumerate\}/);
  assert.match(b, /\\item\[\$\\Rightarrow\$\] also/);
});

test('display formulas: a run of equations is aligned at =', () => {
  const b = build(['$f(n) = 3n^2 + 2n$', '$= O(n^2)$', '$x \\leq y$']);
  assert.match(b, /\\begin\{align\*\}\n {2}f\(n\) &= 3n\^2 \+ 2n \\\\\n {2}&= O\(n\^2\)\n\\end\{align\*\}\n\\\[\n {2}x \\leq y\n\\\]/, 'an inequality without = is not aligned with them');
  const two = build(['$a = b$', '$b = c$']);
  assert.match(two, /\\begin\{align\*\}\n {2}a &= b \\\\\n {2}b &= c\n\\end\{align\*\}/);
  const boxed = build(['$E = mc^2$'], { frame: 0 });
  assert.match(boxed, /\\boxed\{E = mc\^2\}/);
});

test('table style "lines" keeps the drawn rules', () => {
  const { pen } = P.tablePage();
  const { units } = analyze(pen.strokes);
  const b = buildDocument(units, fill(units, READ), { tableStyle: 'lines' }).body;
  assert.match(b, /\\begin\{tabular\}\{\|cc\|c\|\}\n\\hline\n\$a\$ & \$b\$ & \$y\$ \\\\\n\\hline\n0 & 0 & 0/);
  assert.equal((b.match(/\\hline/g) || []).length, 3, 'top, under the header, bottom: as drawn');
});

test('a unit typed in by hand replaces what was read', () => {
  const { pen } = P.tablePage();
  const { units } = analyze(pen.strokes);
  const key = units[0].key;
  const doc = buildDocument(units, {}, { overrides: { [key]: '\\[\n  a^2 + b^2 = c^2\n\\]' } });
  assert.equal(doc.units[0].latex, '\\[\n  a^2 + b^2 = c^2\n\\]');
  assert.match(doc.units[0].html, /class="display"/);
});

test('English notes get English babel and environment names', () => {
  const u = textUnit([{}]);
  const doc = buildDocument([u], { 'L:0': { latex: 'Theorem: P = NP?' } }, { lang: 'en' });
  assert.match(doc.tex, /\\usepackage\[english\]\{babel\}/);
  assert.match(doc.tex, /\\newtheorem\{theorem\}\{Theorem\}/);
  assert.match(buildDocument([u], {}).tex, /\\usepackage\[english\]\{babel\}/, 'English is the default');
  const de = buildDocument([u], { 'L:0': { latex: 'Satz: P = NP?' } }, { lang: 'de' });
  assert.match(de.tex, /\\usepackage\[ngerman\]\{babel\}/);
  assert.match(de.tex, /\\newtheorem\{theorem\}\{Satz\}/);
  assert.match(de.units[0].html, /Satz 1\./);
});

test('environment keywords work in both languages, whatever the notebook language', () => {
  const lines = ['Example: $a^2$', 'Ex. two', 'Note: careful', 'Important: this', 'Cor. three', 'Rem. four', 'Proof. trivial', 'Bsp. fünf', 'Merke: sechs', 'Beweis: klar', 'Kor. sieben'];
  for (const lang of ['en', 'de']) {
    const b = build(lines, undefined, { lang });
    const envs = [...b.matchAll(/\\begin\{(\w+)\}/g)].map(m => m[1]);
    assert.deepEqual(envs, ['example', 'example', 'note', 'note', 'corollary', 'remark', 'proof', 'example', 'note', 'proof', 'corollary'], lang);
  }
  const u = textUnit([{}]);
  const html = buildDocument([u], { 'L:0': { latex: 'Bsp. fünf' } }, { lang: 'en' }).units[0].html;
  assert.match(html, /Example 1\./, 'a German keyword in English notes gets the English title');
  assert.doesNotMatch(build(['Exercise one', 'Notes on graphs'], undefined, { lang: 'en' }), /\\begin\{(example|note)\}/, 'whole words only');
});

const hasPdflatex = (() => { try { execFileSync('pdflatex', ['--version'], { stdio: 'ignore' }); return true; } catch { return false; } })();
test('the exported document compiles with pdflatex', { skip: !hasPdflatex && 'pdflatex not installed' }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'paigares-tex-'));
  try {
    for (const [seed, lang] of [[7, 'de'], [42, 'en']]) {
      const { strokes } = P.fullPage(seed, lang);
      const { units } = analyze(strokes);
      const res = fill(units, READ);
      // put in some text that needs care, and an environment
      const firstText = units.filter(u => u.type === 'text').flatMap(u => u.lines)[1].key;
      res[firstText] = { latex: 'Def. (DFA): 50% der Fälle & mehr_als → $x ≤ y$ „Zitat“' };
      fs.writeFileSync(path.join(dir, 'n.tex'), buildDocument(units, res, { title: 'Test #1', lang }).tex);
      execFileSync('pdflatex', ['-interaction=nonstopmode', '-halt-on-error', 'n.tex'], { cwd: dir, stdio: 'pipe' });
      assert.ok(fs.statSync(path.join(dir, 'n.pdf')).size > 1000);
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('in a column of numbers O reads as 0 and l as 1', () => {
  const { pen } = P.tablePage();
  const { units } = analyze(pen.strokes);
  const res = fill(units, { cells: { 3: ['$a$', '$b$', '$y$', '$o$', '0', 'O', '0', '1', '1', '1', '$o$', 'l', '1', '1', '0'] } });
  const b = buildDocument(units, res).body;
  assert.match(b, /\n0 & 0 & 0 \\\\\n0 & 1 & 1 \\\\\n1 & 0 & 1 \\\\\n1 & 1 & 0 \\\\/);
  assert.match(b, /\$a\$ & \$b\$ & \$y\$/, 'the header is left alone');
});

const hasLualatex = (() => { try { execFileSync('lualatex', ['--version'], { stdio: 'ignore' }); return true; } catch { return false; } })();
test('pixel mode (MinecrafTeX) compiles with lualatex', { skip: !hasLualatex && 'lualatex not installed', timeout: 240000 }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'paigares-px-'));
  try {
    const vendor = new URL('../static/vendor/minecraftex/', import.meta.url).pathname;
    for (const f of fs.readdirSync(vendor)) if (/\.(sty|ttf)$/.test(f)) fs.copyFileSync(path.join(vendor, f), path.join(dir, f));
    const { strokes } = P.fullPage(7);
    const { units } = analyze(strokes);
    fs.writeFileSync(path.join(dir, 'n.tex'), buildDocument(units, fill(units, READ), { pixel: true }).tex);
    execFileSync('lualatex', ['-interaction=nonstopmode', '-halt-on-error', 'n.tex'], { cwd: dir, stdio: 'pipe', timeout: 230000 });
    assert.ok(fs.statSync(path.join(dir, 'n.pdf')).size > 1000);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
