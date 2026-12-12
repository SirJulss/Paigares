// Paigares: units (from analysis.js) + what the models read  ->  LaTeX, and an HTML preview of the same.
//
// buildDocument(units, results, opt) returns one entry per unit with its LaTeX and preview HTML, and
// the whole .tex file. results maps a piece key (a line, a cell, a label) to { latex }; a missing
// result is shown as "being read". The preview is built from the same structure as the LaTeX, not by
// parsing LaTeX, so the two agree; only text the user typed in by hand goes through a small parser.

import { rdp } from './analysis.js';

export const CM_PER_UNIT = 16 / 1000; // the page (1000 units) is about \textwidth (16 cm) wide

// The first word of a line that makes it an environment, in German and English notes alike (whatever
// the notebook's language), with the environment's title in each language.
const ENVS = [
  { re: /^(def(inition)?|def\.)\b/i, env: 'definition', de: 'Definition', en: 'Definition' },
  { re: /^(satz|theorem|thm)\b/i, env: 'theorem', de: 'Satz', en: 'Theorem' },
  { re: /^lemma\b/i, env: 'lemma', de: 'Lemma', en: 'Lemma' },
  { re: /^(korollar|kor|folgerung|corollary|cor)\b/i, env: 'corollary', de: 'Korollar', en: 'Corollary' },
  { re: /^(bsp|beispiel|example|ex)\b/i, env: 'example', de: 'Beispiel', en: 'Example' },
  { re: /^(bem|bemerkung|remark|rem|anmerkung)\b/i, env: 'remark', de: 'Bemerkung', en: 'Remark' },
  { re: /^(merke|wichtig|achtung|note|important)\b/i, env: 'note', de: 'Merke', en: 'Note' },
  { re: /^(beweis|bew|proof|pf)\b/i, env: 'proof', de: 'Beweis', en: 'Proof' },
];
const THEOREM_STYLE = { theorem: 'plain', lemma: 'plain', corollary: 'plain', definition: 'definition', example: 'definition', remark: 'remark', note: 'remark' };

// ------------------------------------------------------------------ text clean-up
const UNI = {
  '→': '\\rightarrow', '⇒': '\\Rightarrow', '⇔': '\\Leftrightarrow', '←': '\\leftarrow', '↔': '\\leftrightarrow', '⟹': '\\Longrightarrow', '⟺': '\\Longleftrightarrow', '↦': '\\mapsto',
  '≤': '\\leq', '≥': '\\geq', '≠': '\\neq', '≈': '\\approx', '≡': '\\equiv', '∈': '\\in', '∉': '\\notin', '⊂': '\\subset', '⊆': '\\subseteq', '⊃': '\\supset', '⊇': '\\supseteq',
  '∪': '\\cup', '∩': '\\cap', '∅': '\\emptyset', '∀': '\\forall', '∃': '\\exists', '∞': '\\infty', '·': '\\cdot', '×': '\\times', '÷': '\\div', '±': '\\pm', '∓': '\\mp',
  '∑': '\\sum', '∏': '\\prod', '∫': '\\int', '√': '\\sqrt', '∂': '\\partial', '∇': '\\nabla', '¬': '\\neg', '∧': '\\land', '∨': '\\lor', '⊕': '\\oplus', '⊗': '\\otimes', '∘': '\\circ',
  'α': '\\alpha', 'β': '\\beta', 'γ': '\\gamma', 'δ': '\\delta', 'ε': '\\varepsilon', 'ζ': '\\zeta', 'η': '\\eta', 'θ': '\\theta', 'λ': '\\lambda', 'μ': '\\mu', 'ν': '\\nu', 'ξ': '\\xi',
  'π': '\\pi', 'ρ': '\\rho', 'σ': '\\sigma', 'τ': '\\tau', 'φ': '\\varphi', 'χ': '\\chi', 'ψ': '\\psi', 'ω': '\\omega', 'Γ': '\\Gamma', 'Δ': '\\Delta', 'Θ': '\\Theta', 'Λ': '\\Lambda',
  'Σ': '\\Sigma', 'Π': '\\Pi', 'Φ': '\\Phi', 'Ψ': '\\Psi', 'Ω': '\\Omega', 'ℕ': '\\mathbb{N}', 'ℤ': '\\mathbb{Z}', 'ℚ': '\\mathbb{Q}', 'ℝ': '\\mathbb{R}', 'ℂ': '\\mathbb{C}',
  '⊥': '\\bot', '⊤': '\\top', '∣': '\\mid', '⌈': '\\lceil', '⌉': '\\rceil', '⌊': '\\lfloor', '⌋': '\\rfloor', '⟨': '\\langle', '⟩': '\\rangle', '′': "'", '−': '-',
};
// in math only: superscript and subscript digits
const SUPSUB = { '⁰': '^{0}', '¹': '^{1}', '²': '^{2}', '³': '^{3}', '⁴': '^{4}', 'ⁿ': '^{n}', '⁻': '^{-}', '₀': '_{0}', '₁': '_{1}', '₂': '_{2}', '₃': '_{3}', '₄': '_{4}', 'ₙ': '_{n}', 'ᵢ': '_{i}' };
const SUPSUB_RE = new RegExp('[' + Object.keys(SUPSUB).join('') + ']', 'g');
const UNI_RE = new RegExp('[' + Object.keys(UNI).join('').replace(/[-\]\\^]/g, '\\$&') + ']', 'g');

// Split text into [{math: bool, s}] at $...$ (and \( \) / \[ \]), keeping escaped \$ as text.
export function segments(t) {
  t = t.replace(/\\\(([\s\S]*?)\\\)/g, (_, m) => `$${m}$`).replace(/\\\[([\s\S]*?)\\\]/g, (_, m) => `$${m}$`).replace(/\$\$([\s\S]*?)\$\$/g, (_, m) => `$${m}$`);
  const out = [];
  let buf = '', math = false;
  for (let i = 0; i < t.length; i++) {
    const c = t[i];
    if (c === '\\' && i + 1 < t.length) { buf += c + t[++i]; continue; }
    if (c === '$') {
      if (buf) out.push({ math, s: buf });
      buf = '';
      math = !math;
      continue;
    }
    buf += c;
  }
  if (buf) out.push({ math, s: buf }); // an unclosed $ leaves the rest as math
  return out;
}

function balance(m) {
  let depth = 0, out = '';
  for (let i = 0; i < m.length; i++) {
    const c = m[i];
    if (c === '\\' && i + 1 < m.length) { out += c + m[++i]; continue; }
    if (c === '{') depth++;
    if (c === '}') { if (depth === 0) continue; depth--; }
    out += c;
  }
  return out + '}'.repeat(depth);
}
export function cleanMath(m) {
  m = m.replace(UNI_RE, c => UNI[c] + ' ').replace(SUPSUB_RE, c => SUPSUB[c]);
  m = m.replace(/\\(begin|end)\s+\{/g, '\\$1{').replace(/\\text\{\s*\}/g, '');
  m = m.replace(/\\(left|right)\s*$/g, '');
  return balance(m).replace(/\s+/g, ' ').trim();
}
export function cleanText(s) {
  s = s.replace(/…/g, '\\ldots{}').replace(/[„“”]/g, '"').replace(/[‚‘’]/g, "'").replace(/–/g, '--').replace(/—/g, '---');
  s = s.replace(UNI_RE, c => `$${UNI[c]}$`);
  s = s.replace(/(^|[^\\])([%&#_])/g, (_, a, c) => `${a}\\${c}`).replace(/(^|[^\\])([%&#_])/g, (_, a, c) => `${a}\\${c}`);
  s = s.replace(/(^|[^\\])\^/g, '$1\\textasciicircum{}');
  return s;
}
// Recognized line -> safe LaTeX (text with $math$)
export function cleanLine(t) {
  t = (t || '').replace(/^```[a-z]*\s*|\s*```$/g, '').trim();
  return segments(t)
    .map(seg => (seg.math ? (seg.s.trim() ? `$${cleanMath(seg.s)}$` : '') : cleanText(seg.s)))
    .join('')
    .replace(/\s{2,}/g, ' ')
    .trim();
}
const isMathOnly = t => {
  const segs = segments(t.trim().replace(/[.,;]$/, ''));
  return segs.length === 1 && segs[0].math && segs[0].s.trim() !== '';
};
const mathOf = t => segments(t.trim().replace(/[.,;]$/, ''))[0].s.trim();

// ------------------------------------------------------------------ HTML helpers
export const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const TEXT_CMDS = { textbf: 'b', textit: 'i', emph: 'em', underline: 'u', texttt: 'code', textsc: 'span' };
const ACCENTS = { '"a': 'ä', '"o': 'ö', '"u': 'ü', '"A': 'Ä', '"O': 'Ö', '"U': 'Ü', ss: 'ß' };
// LaTeX text (not math) -> HTML, for the handful of commands recognized text and hand edits use
function textHtml(s) {
  let out = '';
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '\\') {
      const m = /^\\([A-Za-z]+|.)(\{\})?/.exec(s.slice(i));
      const name = m[1];
      i += m[0].length - 1;
      if (TEXT_CMDS[name] && s[i + 1] === '{') {
        let d = 0, j = i + 1;
        for (; j < s.length; j++) { if (s[j] === '{') d++; else if (s[j] === '}' && --d === 0) break; }
        const tag = TEXT_CMDS[name];
        out += `<${tag}>${textHtml(s.slice(i + 2, j))}</${tag}>`;
        i = j;
      } else if (ACCENTS[name]) out += ACCENTS[name];
      else if (ACCENTS['"' + s[i + 1]] && name === '"') { out += ACCENTS['"' + s[i + 1]]; i++; }
      else if (name === 'ldots') out += '…';
      else if (name === 'textasciicircum') out += '^';
      else if (name === '\\') out += '<br>';
      else if ('%&#_{}$ '.includes(name)) out += esc(name);
      else if (name === 'LaTeX') out += 'L<sup>A</sup>T<sub>E</sub>X';
      else out += `<span class="cmd">${esc('\\' + name)}</span>`;
      continue;
    }
    if (c === '{' || c === '}') continue;
    if (c === '~') { out += '&nbsp;'; continue; }
    if (s.startsWith('---', i)) { out += '—'; i += 2; continue; }
    if (s.startsWith('--', i)) { out += '–'; i += 1; continue; }
    out += esc(c);
  }
  return out;
}

// ------------------------------------------------------------------ the builder
export function buildDocument(units, results = {}, opt = {}) {
  const o = {
    lang: 'en', tableStyle: 'booktabs', title: '', author: '', date: '', overrides: {}, unitTypes: {}, strokes: null,
    math: (m, display) => `<code>${esc(m)}</code>`,
    ...opt,
  };
  // the placeholder for a piece not read yet is part of the document, so it is in the notes' language
  const words = o.lang === 'de' ? { reading: 'liest', pending: 'wird gelesen' } : { reading: 'reading', pending: 'being read' };
  const counters = { section: 0, subsection: 0, subsubsection: 0, env: {} };
  const ctx = { o, results, counters, words, used: new Set() };
  // heading levels: when nothing is marked as a main heading, underlined ones become main headings
  const levels = units.filter(u => u.type === 'text').flatMap(u => u.lines.filter(l => l.heading).map(l => headingLevel(l, ctx)));
  ctx.promote = levels.length && !levels.includes(1);
  const out = [];
  for (const u of units) {
    let r;
    const ov = o.overrides[u.key];
    const as = o.unitTypes[u.key];
    if (ov != null) r = { latex: ov, html: freeHtml(ov, ctx) };
    else if (as === 'ink' && o.strokes) r = inkUnit(u, ctx);
    else if (as === 'code' && u.type === 'text') r = codeUnit(u, ctx);
    else if (u.type === 'text') r = textUnit(u, ctx, as === 'math');
    else if (u.type === 'table') r = tableUnit(u, ctx);
    else if (u.type === 'graph') r = graphUnit(u, ctx);
    else if (u.type === 'sketch') r = sketchUnit(u, ctx);
    else if (u.type === 'rule') r = { latex: '\\noindent\\rule{\\linewidth}{0.4pt}', html: '<hr>' };
    else continue;
    out.push({ key: u.key, type: u.type, as: as || null, box: u.box, ...r });
  }
  const body = out.map(u => u.latex).join('\n\n');
  return { units: out, body, tex: wrapDocument(body, o) };
}

function piece(ctx, key) {
  const r = ctx.results[key];
  if (!r) return null;
  return r.latex == null ? '' : r.latex;
}
const pendingTex = ctx => `% (${ctx.words.pending} …)`;
const pendingHtml = (ctx, w = 60) => `<span class="pending" style="width:${Math.max(3, Math.min(100, w))}%" title="${ctx.words.pending}"></span>`;

function inlineHtml(t, ctx) {
  return segments(t).map(s => (s.math ? ctx.o.math(s.s, false) : textHtml(s.s))).join('');
}

function headingLevel(l, ctx) {
  return l.big && l.underline ? 1 : l.underline >= 2 ? 1 : l.big ? 1 : 2;
}

// ---- text
function classifyLine(l, raw, ctx) {
  let t = cleanLine(raw);
  if (l.heading) {
    let level = headingLevel(l, ctx);
    if (ctx.promote) level = 1;
    const num = /^((\d+)(\.\d+)*)\.?\s+(?=\S)/.exec(t);
    if (num) {
      level = Math.min(3, num[1].split('.').length);
      t = t.slice(num[0].length);
    }
    return { kind: 'heading', level, t: t.replace(/[:.]$/, '') };
  }
  let item = l.bullet ? 'itemize' : null, label = null;
  const dash = /^(?:[-–•*·]|\$\\(?:cdot|bullet)\$)\s+/.exec(t);
  const arrow = /^(?:->|=>|\$\\(?:rightarrow|Rightarrow|to|implies|Longrightarrow)\s*\$)\s*/.exec(t);
  const enumM = /^(\d{1,2}|[a-h]|[ivx]{1,4})[.)]\s+/.exec(t);
  if (!item && dash) { item = 'itemize'; t = t.slice(dash[0].length); }
  else if (arrow && !l.bullet) { item = 'itemize'; label = arrow[0].includes('Rightarrow') || arrow[0].startsWith('=>') || arrow[0].includes('implies') ? '$\\Rightarrow$' : '$\\rightarrow$'; t = t.slice(arrow[0].length); }
  else if (!item && enumM) { item = 'enumerate'; t = t.slice(enumM[0].length); }
  for (const e of ENVS) {
    const m = e.re.exec(t);
    if (!m) continue;
    let rest = t.slice(m[0].length).replace(/^\.?\s*/, '');
    let name = null;
    const nm = /^\(([^)]{1,60})\)\s*/.exec(rest);
    if (nm) { name = nm[1]; rest = rest.slice(nm[0].length); }
    rest = rest.replace(/^[:.]\s*/, '');
    return { kind: 'env', env: e.env, name, t: rest, item, label };
  }
  if (!item && isMathOnly(t)) return { kind: 'display', m: mathOf(t) };
  return { kind: item ? 'item' : 'text', list: item, label, depth: l.indent || 0, t };
}

function textUnit(u, ctx, asMath = false) {
  const parts = u.lines.map(l => {
    const raw = piece(ctx, l.key);
    if (raw == null) return { kind: 'pending', w: (l.box[2] - l.box[0]) / 10 };
    if (raw === '') return { kind: 'empty' };
    if (asMath) return { kind: 'display', m: asFormula(raw) };
    return classifyLine(l, raw, ctx);
  }).filter(p => p.kind !== 'empty');
  const tex = [], html = [];
  let env = null;
  const lists = []; // stack of {list, depth}
  let para = [], paraHtml = [];
  const flushPara = () => {
    if (para.length) {
      tex.push(para.join('\n'));
      html.push(`<p>${paraHtml.join(' ')}</p>`);
    }
    para = [];
    paraHtml = [];
  };
  const closeLists = (toDepth = -1) => {
    while (lists.length && lists[lists.length - 1].depth > toDepth) {
      const l = lists.pop();
      tex.push(`\\end{${l.list}}`);
      html.push(l.list === 'itemize' ? '</ul>' : '</ol>');
    }
  };
  const openEnv = p => {
    flushPara();
    closeLists();
    closeEnv();
    env = p.env;
    const name = p.name ? `[${cleanText(p.name)}]` : '';
    tex.push(`\\begin{${env}}${name}`);
    const title = ENVS.find(e => e.env === env)[ctx.o.lang === 'de' ? 'de' : 'en'];
    let numTxt = '';
    if (env !== 'proof') {
      ctx.counters.env[env] = (ctx.counters.env[env] || 0) + 1;
      numTxt = ' ' + ctx.counters.env[env];
    }
    html.push(`<div class="env env-${env}"><span class="env-head">${esc(title)}${numTxt}${p.name ? ` (${textHtml(cleanText(p.name))})` : ''}.</span> `);
  };
  const closeEnv = () => {
    if (!env) return;
    flushPara();
    closeLists();
    tex.push(`\\end{${env}}`);
    html.push(env === 'proof' ? '<span class="qed">□</span></div>' : '</div>');
    env = null;
  };
  // runs of display formulas: two or more with = signs line up as align*
  for (let i = 0; i < parts.length; i++) {
    const p = parts[i];
    if (p.kind === 'pending') {
      para.push(pendingTex(ctx));
      paraHtml.push(pendingHtml(ctx, p.w));
      continue;
    }
    if (p.kind === 'heading') {
      closeEnv(); flushPara(); closeLists();
      const cmd = ['section', 'subsection', 'subsubsection'][p.level - 1];
      tex.push(`\\${cmd}{${p.t}}`);
      ctx.counters[cmd]++;
      if (cmd === 'section') { ctx.counters.subsection = 0; ctx.counters.subsubsection = 0; }
      if (cmd === 'subsection') ctx.counters.subsubsection = 0;
      const num = [ctx.counters.section, ctx.counters.subsection, ctx.counters.subsubsection].slice(0, p.level).join('.');
      html.push(`<h${p.level + 1}><span class="secnum">${num}</span>${inlineHtml(p.t, ctx)}</h${p.level + 1}>`);
      continue;
    }
    if (p.kind === 'env') {
      openEnv(p);
      if (p.item) {
        parts[i] = { ...p, kind: 'item', list: p.item };
        i--;
        continue;
      }
      if (p.t) {
        if (isMathOnly(p.t)) parts.splice(i + 1, 0, { kind: 'display', m: mathOf(p.t) });
        else { para.push(p.t); paraHtml.push(inlineHtml(p.t, ctx)); }
      }
      continue;
    }
    if (p.kind === 'display') {
      flushPara();
      const run = [p.m];
      while (parts[i + 1] && parts[i + 1].kind === 'display') run.push(parts[++i].m);
      // consecutive formulas that each have an = (a derivation) are aligned at their first =
      const hasEq = m => topEq(m) >= 0;
      for (let a = 0; a < run.length;) {
        let z = a;
        while (z < run.length && hasEq(run[z])) z++;
        if (z - a >= 2) {
          const rows = run.slice(a, z).map(m => {
            const k = topEq(m);
            return k === 0 ? `&${m}` : `${m.slice(0, k).trim()} &${m.slice(k)}`;
          });
          tex.push(`\\begin{align*}\n  ${rows.join(' \\\\\n  ')}\n\\end{align*}`);
          html.push(`<div class="display">${ctx.o.math(`\\begin{aligned}${rows.join('\\\\')}\\end{aligned}`, true)}</div>`);
          a = z;
          continue;
        }
        const m = run[a++];
        const box = u.frame != null && parts.length === 1;
        tex.push(box ? `\\[\n  \\boxed{${m}}\n\\]` : `\\[\n  ${m}\n\\]`);
        html.push(`<div class="display">${ctx.o.math(box ? `\\boxed{${m}}` : m, true)}</div>`);
      }
      continue;
    }
    if (p.kind === 'item') {
      flushPara();
      const top = lists[lists.length - 1];
      if (!top || p.depth > top.depth) {
        lists.push({ list: p.list, depth: p.depth });
        tex.push(`\\begin{${p.list}}`);
        html.push(p.list === 'itemize' ? '<ul>' : '<ol>');
      } else {
        closeLists(p.depth);
        const t2 = lists[lists.length - 1];
        if (!t2 || t2.list !== p.list) {
          closeLists(p.depth - 1);
          lists.push({ list: p.list, depth: p.depth });
          tex.push(`\\begin{${p.list}}`);
          html.push(p.list === 'itemize' ? '<ul>' : '<ol>');
        }
      }
      tex.push(`  \\item${p.label ? `[${p.label}]` : ''} ${p.t}`);
      html.push(`<li${p.label ? ` data-label="${esc(p.label.includes('Right') ? '⇒' : '→')}" class="lab"` : ''}>${inlineHtml(p.t, ctx)}</li>`);
      continue;
    }
    // plain text: inside a list with an indent it continues the item
    const top = lists[lists.length - 1];
    if (top && p.depth > 0) {
      tex[tex.length - 1] += ' ' + p.t;
      html[html.length - 1] = html[html.length - 1].replace(/<\/li>$/, ' ' + inlineHtml(p.t, ctx) + '</li>');
      continue;
    }
    closeLists();
    // a word split over two lines with a hyphen
    if (para.length && /[a-zäöüß]-$/.test(para[para.length - 1]) && /^[a-zäöüß]/.test(p.t)) {
      para[para.length - 1] = para[para.length - 1].slice(0, -1) + p.t;
      paraHtml[paraHtml.length - 1] = inlineHtml(para[para.length - 1], ctx);
    } else {
      para.push(p.t);
      paraHtml.push(inlineHtml(p.t, ctx));
    }
  }
  flushPara();
  closeLists();
  closeEnv();
  let latex = tex.join('\n');
  let h = html.join('\n');
  if (u.frame != null && !(parts.length === 1 && parts[0].kind === 'display')) {
    latex = `\\begin{center}\n\\fbox{\\begin{minipage}{0.92\\linewidth}\n${latex}\n\\end{minipage}}\n\\end{center}`;
    h = `<div class="framed">${h}</div>`;
  }
  return { latex, html: h };
}

// the first = outside braces (not part of <=, >=, != or \=), -1 if none
function topEq(m) {
  let d = 0;
  for (let i = 0; i < m.length; i++) {
    const c = m[i];
    if (c === '\\') { i++; continue; }
    if (c === '{') d++;
    else if (c === '}') d--;
    else if (c === '=' && d === 0 && !(i > 0 && '<>!'.includes(m[i - 1]))) return i;
  }
  return -1;
}

// a reading as one formula: math stays, words go into \text{}
function asFormula(raw) {
  if (!/\$|\\\(|\\\[/.test(raw)) return cleanMath(raw.trim()); // no $ at all: all of it is the formula
  return segments(cleanLine(raw)).map(seg => (seg.math ? seg.s : seg.s.trim() ? `\\text{${seg.s}}` : seg.s)).join('').trim();
}

// ---- program code: the lines as read, indented as written
function codeUnit(u, ctx) {
  const x0 = Math.min(...u.lines.map(l => l.box[0]));
  const lines = u.lines.map(l => {
    const raw = piece(ctx, l.key);
    const steps = Math.max(0, Math.round((l.box[0] - x0) / (1.6 * (l.S || 30))));
    if (raw == null) return { pending: true, s: '' };
    return { s: ' '.repeat(4 * steps) + raw.replace(/\\end\{lstlisting\}/g, '\\end {lstlisting}').trimEnd() };
  });
  ctx.used.add('listings');
  const latex = `\\begin{lstlisting}\n${lines.map(l => l.s).join('\n')}\n\\end{lstlisting}`;
  const html = `<pre class="code">${lines.map(l => (l.pending ? pendingHtml(ctx, 40) : esc(l.s))).join('\n')}</pre>`;
  return { latex, html };
}

// ---- freehand: the strokes themselves, smoothed (for drawings the other kinds do not capture)
function inkUnit(u, ctx) {
  const b = u.box, pad = 0.15;
  const X = x => pad + (x - b[0]) * CM_PER_UNIT, Y = y => pad + (y - b[1]) * CM_PER_UNIT;
  const tex = [], svg = [];
  for (const id of u.ids) {
    const st = ctx.o.strokes.get(id);
    if (!st || !st.pts.length) continue;
    const q = rdp(st.pts.map(p => [p[0], p[1]]), 0.8);
    if (q.length === 1 || Math.hypot(q[q.length - 1][0] - q[0][0], q[q.length - 1][1] - q[0][1]) < 2 && q.length <= 2) {
      tex.push(`  \\fill (${f2(X(q[0][0]))}, ${f2(-Y(q[0][1]))}) circle [radius=0.03];`);
      svg.push(`<circle cx="${f2(X(q[0][0]) * SVG_PX_PER_CM)}" cy="${f2(Y(q[0][1]) * SVG_PX_PER_CM)}" r="1.2" class="dot"/>`);
      continue;
    }
    const pts = q.map(p => `(${f2(X(p[0]))}, ${f2(-Y(p[1]))})`).join(' ');
    tex.push(q.length > 2 ? `  \\draw plot[smooth, tension=0.5] coordinates {${pts}};` : `  \\draw ${pts.replace(') (', ') -- (')};`);
    svg.push(`<path d="M${q.map(p => `${f2(X(p[0]) * SVG_PX_PER_CM)},${f2(Y(p[1]) * SVG_PX_PER_CM)}`).join(' L')}"/>`);
  }
  const Wcm = (b[2] - b[0]) * CM_PER_UNIT + 2 * pad, Hcm = (b[3] - b[1]) * CM_PER_UNIT + 2 * pad;
  const latex = `\\begin{center}\n\\begin{tikzpicture}[line width=0.6pt, line cap=round, line join=round]\n${tex.join('\n')}\n\\end{tikzpicture}\n\\end{center}`;
  return { latex, html: svgWrap(Wcm, Hcm, svg.join(''), '').replace('class="figure"', 'class="figure ink"') };
}

// ---- tables
function tableUnit(u, ctx) {
  const grid = Array.from({ length: u.nrow }, () => Array(u.ncol).fill(''));
  const pending = Array.from({ length: u.nrow }, () => Array(u.ncol).fill(false));
  for (const c of u.cells) {
    const r = piece(ctx, c.key);
    if (r == null) pending[c.r][c.c] = true;
    else grid[c.r][c.c] = cleanLine(r);
  }
  // in a column of numbers, a round O is a 0 and a stroke like l or | is a 1 (as in Mathboard's matrix fix)
  const ZERO = new Set(['o', 'O', '$o$', '$O$', '$0$', '$\\circ$']), ONE = new Set(['l', 'I', '|', '$l$', '$I$', '$|$', '$1$', '$\\ell$']);
  for (let j = 0; j < u.ncol; j++) {
    const col = grid.map(r => r[j]).filter(Boolean);
    const nums = col.filter(v => /^-?\d+([.,]\d+)?$/.test(v)).length;
    if (nums && nums >= (col.length - col.filter(v => ZERO.has(v) || ONE.has(v)).length) / 2) {
      for (const r of grid) r[j] = ZERO.has(r[j]) ? '0' : ONE.has(r[j]) ? '1' : r[j];
    }
  }
  const numeric = s => !s || /^\$?[-+\d.,\s/()^_{}\\a-zA-Z]{0,8}\$?$/.test(s) && (isMathOnly(s) || /^[-+\d.,\s]+$/.test(s) || s.length <= 3);
  const align = Array.from({ length: u.ncol }, (_, j) => (grid.slice(1).every(r => numeric(r[j])) ? 'c' : 'l'));
  const booktabs = ctx.o.tableStyle !== 'lines';
  let spec;
  if (booktabs) spec = '@{}' + align.join('') + '@{}';
  else spec = align.map((a, j) => (u.vlines.includes(j) ? '|' : '') + a).join('') + (u.vlines.includes(u.ncol) ? '|' : '');
  const rows = [];
  const rule = i => {
    if (booktabs) {
      if (i === 0) return '\\toprule';
      if (i === u.nrow) return '\\bottomrule';
      return u.hlines.includes(i) ? '\\midrule' : null;
    }
    return u.hlines.includes(i) ? '\\hline' : null;
  };
  for (let i = 0; i <= u.nrow; i++) {
    const r = rule(i);
    if (r) rows.push(r);
    if (i < u.nrow) rows.push(grid[i].map((s, j) => (pending[i][j] ? '{}' : s)).join(' & ') + ' \\\\');
  }
  const latex = `\\begin{center}\n\\begin{tabular}{${spec}}\n${rows.join('\n')}\n\\end{tabular}\n\\end{center}`;
  const cls = booktabs ? 'booktabs' : 'lines';
  const trs = grid.map((r, i) => {
    const tds = r.map((s, j) => {
      const b = [];
      if (!booktabs && u.vlines.includes(j)) b.push('bl');
      if (!booktabs && j === u.ncol - 1 && u.vlines.includes(u.ncol)) b.push('br');
      return `<td class="${[align[j], ...b].join(' ')}">${pending[i][j] ? pendingHtml(ctx, 70) : inlineHtml(s, ctx)}</td>`;
    }).join('');
    const rc = [];
    if (booktabs) { if (i === 0) rc.push('top'); if (i === u.nrow - 1) rc.push('bottom'); if (u.hlines.includes(i) && i > 0) rc.push('mid'); }
    else { if (u.hlines.includes(i)) rc.push('ht'); if (i === u.nrow - 1 && u.hlines.includes(u.nrow)) rc.push('hb'); }
    return `<tr class="${rc.join(' ')}">${tds}</tr>`;
  }).join('');
  return { latex, html: `<div class="tablewrap"><table class="${cls}">${trs}</table></div>` };
}

// ---- drawings: shared helpers
const f2 = v => (Math.round(v * 100) / 100).toFixed(2).replace(/\.?0+$/, '') || '0';
function labelTex(ctx, lab) {
  if (!lab) return '';
  const r = piece(ctx, lab.key);
  if (r == null) return '';
  return cleanLine(r);
}
function labelHtml(ctx, lab) {
  if (!lab) return '';
  const r = piece(ctx, lab.key);
  if (r == null) return pendingHtml(ctx, 100);
  return inlineHtml(cleanLine(r), ctx);
}
// snap values that lie within tol of each other to their mean (keeps rows and columns of nodes aligned)
function snap(vals, tol) {
  const idx = vals.map((v, i) => [v, i]).sort((a, b) => a[0] - b[0]);
  const out = vals.slice();
  let grp = [];
  const flush = () => {
    if (!grp.length) return;
    const m = grp.reduce((a, [v]) => a + v, 0) / grp.length;
    for (const [, i] of grp) out[i] = m;
    grp = [];
  };
  for (const e of idx) {
    if (grp.length && e[0] - grp[grp.length - 1][0] > tol) flush();
    grp.push(e);
  }
  flush();
  return out;
}
const SVG_PX_PER_CM = 34;
function svgWrap(wcm, hcm, inner, labels) {
  const W = wcm * SVG_PX_PER_CM, H = hcm * SVG_PX_PER_CM;
  return `<div class="figure"><div class="fig" style="width:${Math.ceil(W)}px;height:${Math.ceil(H)}px"><svg viewBox="0 0 ${f2(W)} ${f2(H)}" width="${Math.ceil(W)}" height="${Math.ceil(H)}"><defs><marker id="ah" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="currentColor"/></marker></defs>${inner}</svg>${labels}</div></div>`;
}
const lbl = (x, y, html, cls = '') => `<div class="lbl ${cls}" style="left:${f2(x * SVG_PX_PER_CM)}px;top:${f2(y * SVG_PX_PER_CM)}px">${html}</div>`;

// ---- graphs (automata, flowcharts)
function graphUnit(u, ctx) {
  const pad = 0.6;
  const x0 = Math.min(...u.nodes.map(n => n.cx - n.rx)), y0 = Math.min(...u.nodes.map(n => n.cy - n.ry));
  const S = Math.max(10, ...u.nodes.map(n => Math.min(n.rx, n.ry))) / 1.5;
  const xs = snap(u.nodes.map(n => n.cx), 0.6 * S), ys = snap(u.nodes.map(n => n.cy), 0.6 * S);
  const pos = new Map(u.nodes.map((n, i) => [n.nid, [pad + (xs[i] - x0) * CM_PER_UNIT, pad + (ys[i] - y0) * CM_PER_UNIT]]));
  const name = nid => `n${nid}`;
  const circles = u.nodes.filter(n => n.shape === 'circle');
  const diam = circles.length ? circles.reduce((a, n) => a + n.rx + n.ry, 0) / circles.length * CM_PER_UNIT : 1;
  const size = Math.min(1.6, Math.max(0.75, diam));
  const lines = [];
  const opts = [`>=Stealth`, `auto`, `semithick`, `every state/.style={draw, minimum size=${f2(size)}cm, inner sep=1pt}`, 'initial text={}'];
  for (const n of u.nodes) {
    const [x, y] = pos.get(n.nid);
    const o = [];
    if (n.shape === 'circle') o.push('state');
    else if (n.shape === 'rect') o.push('draw', 'rectangle', 'rounded corners=2pt', `minimum width=${f2(2 * n.rx * CM_PER_UNIT)}cm`, `minimum height=${f2(2 * n.ry * CM_PER_UNIT)}cm`);
    else if (n.shape === 'diamond') o.push('draw', 'diamond', 'aspect=1.6', 'inner sep=1pt');
    if (n.accepting) o.push('accepting');
    if (n.initial) {
      const e = u.edges.find(e => e.initial && e.to === n.nid);
      const a = e.pts[0], dx = a[0] - n.cx, dy = a[1] - n.cy;
      const where = Math.abs(dx) > Math.abs(dy) ? (dx < 0 ? 'left' : 'right') : dy < 0 ? 'above' : 'below';
      o.push('initial', ...(where !== 'left' ? [`initial where=${where}`] : []));
    }
    lines.push(`  \\node[${o.join(', ')}] (${name(n.nid)}) at (${f2(x)}, ${f2(-y)}) {${labelTex(ctx, n.label)}};`);
  }
  const paths = [];
  for (const e of u.edges) {
    if (e.initial) continue;
    const lab = e.label ? labelTex(ctx, e.label) : '';
    if (e.from < 0 || e.to < 0) {
      const n = e.from >= 0 ? e.from : e.to;
      const p = e.from >= 0 ? e.pts[e.pts.length - 1] : e.pts[0];
      const fx = pad + (p[0] - x0) * CM_PER_UNIT, fy = pad + (p[1] - y0) * CM_PER_UNIT;
      paths.push(e.from >= 0 ? `  \\draw[${e.dir}] (${name(n)}) -- (${f2(fx)}, ${f2(-fy)});` : `  \\draw[${e.dir}] (${f2(fx)}, ${f2(-fy)}) -- (${name(n)});`);
      continue;
    }
    const eo = [e.dir];
    if (e.loop) eo.push(`loop ${e.loopDir}`);
    else if (e.bend) eo.push(`bend ${e.bend > 0 ? 'left' : 'right'}${Math.abs(e.bend) !== 30 ? '=' + Math.abs(e.bend) : ''}`);
    // the label goes where it was written: auto puts it left of the direction, swap puts it right
    let side = '';
    if (e.label && !e.loop && !e.bend) {
      const a = e.pts[0], z = e.pts[e.pts.length - 1], c = [(e.label.box[0] + e.label.box[2]) / 2, (e.label.box[1] + e.label.box[3]) / 2];
      const off = (c[0] - a[0]) * (z[1] - a[1]) - (c[1] - a[1]) * (z[0] - a[0]);
      if (off < 0) side = 'swap';
    }
    paths.push(`  (${name(e.from)}) edge[${eo.join(', ')}] node${side ? `[${side}]` : ''} {${lab}} (${e.loop ? '' : name(e.to)})`);
  }
  const free = u.labels.map(l => {
    const cx = pad + ((l.box[0] + l.box[2]) / 2 - x0) * CM_PER_UNIT, cy = pad + ((l.box[1] + l.box[3]) / 2 - y0) * CM_PER_UNIT;
    return `  \\node at (${f2(cx)}, ${f2(-cy)}) {${labelTex(ctx, l)}};`;
  });
  const edgeLines = paths.filter(p => !p.startsWith('  \\draw'));
  const drawLines = paths.filter(p => p.startsWith('  \\draw'));
  const tex = [
    '\\begin{center}',
    `\\begin{tikzpicture}[${opts.join(', ')}]`,
    ...lines,
    ...(edgeLines.length ? ['  \\path' + edgeLines.map((p, i) => (i ? '       ' : ' ') + p.trim()).join('\n') + ';'] : []),
    ...drawLines,
    ...free,
    '\\end{tikzpicture}',
    '\\end{center}',
  ].join('\n');
  // preview: the same geometry as SVG
  const allX = [...pos.values()].map(p => p[0]), allY = [...pos.values()].map(p => p[1]);
  const extra = u.edges.flatMap(e => e.pts).map(p => [pad + (p[0] - x0) * CM_PER_UNIT, pad + (p[1] - y0) * CM_PER_UNIT]);
  const lb = [...u.labels, ...u.edges.filter(e => e.label).map(e => e.label)].map(l => [pad + (l.box[2] - x0) * CM_PER_UNIT, pad + (l.box[3] - y0) * CM_PER_UNIT]);
  const minX = Math.min(0, ...extra.map(p => p[0] - 0.3)), minY = Math.min(0, ...extra.map(p => p[1] - 0.3), ...u.edges.filter(e => e.loop).map(e => pos.get(e.from)[1] - size * 1.6));
  const Wcm = Math.max(...allX, ...extra.map(p => p[0]), ...lb.map(p => p[0])) + pad - minX + size / 2;
  const Hcm = Math.max(...allY, ...extra.map(p => p[1]), ...lb.map(p => p[1])) + pad - minY + size / 2;
  const P = (x, y) => [(x - minX) * SVG_PX_PER_CM, (y - minY) * SVG_PX_PER_CM];
  const svg = [], labs = [];
  const r = size / 2;
  for (const n of u.nodes) {
    const [x, y] = pos.get(n.nid), [px, py] = P(x, y);
    if (n.shape === 'circle') {
      svg.push(`<circle cx="${f2(px)}" cy="${f2(py)}" r="${f2(r * SVG_PX_PER_CM)}"/>`);
      if (n.accepting) svg.push(`<circle cx="${f2(px)}" cy="${f2(py)}" r="${f2(r * SVG_PX_PER_CM - 3.5)}"/>`);
    } else if (n.shape === 'rect') {
      const w = n.rx * CM_PER_UNIT * SVG_PX_PER_CM, h = n.ry * CM_PER_UNIT * SVG_PX_PER_CM;
      svg.push(`<rect x="${f2(px - w)}" y="${f2(py - h)}" width="${f2(2 * w)}" height="${f2(2 * h)}" rx="3"/>`);
    } else {
      const w = n.rx * CM_PER_UNIT * SVG_PX_PER_CM, h = n.ry * CM_PER_UNIT * SVG_PX_PER_CM;
      svg.push(`<path d="M${f2(px)},${f2(py - h)} L${f2(px + w)},${f2(py)} L${f2(px)},${f2(py + h)} L${f2(px - w)},${f2(py)} Z"/>`);
    }
    if (n.initial) {
      const e = u.edges.find(e => e.initial && e.to === n.nid);
      const a = e.pts[0], dx = a[0] - n.cx, dy = a[1] - n.cy, L = Math.hypot(dx, dy) || 1;
      const ux = dx / L, uy = dy / L;
      svg.push(`<path class="arrow" d="M${f2(px + ux * (r + 0.7) * SVG_PX_PER_CM)},${f2(py + uy * (r + 0.7) * SVG_PX_PER_CM)} L${f2(px + ux * r * SVG_PX_PER_CM)},${f2(py + uy * r * SVG_PX_PER_CM)}" marker-end="url(#ah)"/>`);
    }
    labs.push(lbl(x - minX, y - minY, labelHtml(ctx, n.label), 'c'));
  }
  const shift = ([x, y], [tx, ty], d) => { const L = Math.hypot(tx - x, ty - y) || 1; return [x + ((tx - x) / L) * d, y + ((ty - y) / L) * d]; };
  for (const e of u.edges) {
    if (e.initial) continue;
    const mk = (e.dir === '->' || e.dir === '<->' ? ' marker-end="url(#ah)"' : '') + (e.dir === '<->' ? ' marker-start="url(#ah)"' : '');
    let d, mid;
    if (e.from >= 0 && e.to >= 0 && !e.loop) {
      const A = pos.get(e.from), B = pos.get(e.to);
      const th = (e.bend * Math.PI) / 180;
      const dx = B[0] - A[0], dy = B[1] - A[1], L = Math.hypot(dx, dy);
      // control point: the bend turns the start direction by th towards the left (screen: (dy, -dx))
      const h = Math.tan(th / 2) * L / 2;
      const cx = (A[0] + B[0]) / 2 + (dy / L) * h * 2, cy = (A[1] + B[1]) / 2 - (dx / L) * h * 2;
      const a = shift(A, [cx, cy], r), b = shift(B, [cx, cy], r);
      const pa = P(...a), pb = P(...b), pc = P(cx, cy);
      d = `M${f2(pa[0])},${f2(pa[1])} Q${f2(pc[0])},${f2(pc[1])} ${f2(pb[0])},${f2(pb[1])}`;
      mid = [(a[0] + 2 * cx + b[0]) / 4, (a[1] + 2 * cy + b[1]) / 4];
      // label offset to the side it is written on (left of the direction unless swapped)
      const side = e.label ? (e.bend ? Math.sign(e.bend) : (() => { const c = [(e.label.box[0] + e.label.box[2]) / 2, (e.label.box[1] + e.label.box[3]) / 2]; const p0 = e.pts[0], p1 = e.pts[e.pts.length - 1]; return (c[0] - p0[0]) * (p1[1] - p0[1]) - (c[1] - p0[1]) * (p1[0] - p0[0]) < 0 ? -1 : 1; })()) : 1;
      mid = [mid[0] + (dy / L) * 0.32 * side, mid[1] - (dx / L) * 0.32 * side];
    } else if (e.loop) {
      const C = pos.get(e.from);
      const dir = { above: [0, -1], below: [0, 1], left: [-1, 0], right: [1, 0] }[e.loopDir];
      const n = [dir[1], -dir[0]];
      const a = [C[0] + (dir[0] * 0.8 + n[0] * 0.6) * r, C[1] + (dir[1] * 0.8 + n[1] * 0.6) * r];
      const b = [C[0] + (dir[0] * 0.8 - n[0] * 0.6) * r, C[1] + (dir[1] * 0.8 - n[1] * 0.6) * r];
      const c1 = [C[0] + (dir[0] * 2.6 + n[0] * 1.2) * r, C[1] + (dir[1] * 2.6 + n[1] * 1.2) * r];
      const c2 = [C[0] + (dir[0] * 2.6 - n[0] * 1.2) * r, C[1] + (dir[1] * 2.6 - n[1] * 1.2) * r];
      const [pa, pb, p1, p2] = [a, b, c1, c2].map(p => P(...p));
      d = `M${f2(pa[0])},${f2(pa[1])} C${f2(p1[0])},${f2(p1[1])} ${f2(p2[0])},${f2(p2[1])} ${f2(pb[0])},${f2(pb[1])}`;
      mid = [C[0] + dir[0] * 2.45 * r + dir[0] * 0.25, C[1] + dir[1] * 2.45 * r + dir[1] * 0.25];
    } else {
      const pts = e.pts.map(p => P(pad + (p[0] - x0) * CM_PER_UNIT, pad + (p[1] - y0) * CM_PER_UNIT));
      d = 'M' + pts.map(p => `${f2(p[0])},${f2(p[1])}`).join(' L');
      mid = null;
    }
    svg.push(`<path class="arrow" d="${d}"${mk}/>`);
    if (e.label && mid) labs.push(lbl(mid[0] - minX, mid[1] - minY, labelHtml(ctx, e.label), 'c'));
  }
  for (const l of u.labels) {
    const cx = pad + ((l.box[0] + l.box[2]) / 2 - x0) * CM_PER_UNIT, cy = pad + ((l.box[1] + l.box[3]) / 2 - y0) * CM_PER_UNIT;
    labs.push(lbl(cx - minX, cy - minY, labelHtml(ctx, l), 'c'));
  }
  return { latex: tex, html: svgWrap(Wcm, Hcm, svg.join(''), labs.join('')) };
}

// ---- sketches: straightened lines, fitted circles and boxes, smoothed curves, typeset labels
function sketchUnit(u, ctx) {
  const b = u.box, pad = 0.2;
  const JOIN = 15; // line ends closer than this (page units) are joined
  const X = x => pad + (x - b[0]) * CM_PER_UNIT, Y = y => pad + (y - b[1]) * CM_PER_UNIT;
  // join line ends that almost meet (the corner of two axes, the vertices of a triangle)
  const ends = [];
  for (const p of u.prims) if (p.pts && (p.kind === 'line' || p.kind === 'polyline')) ends.push(p.pts[0], p.pts[p.pts.length - 1]);
  for (let i = 0; i < ends.length; i++) for (let j = i + 1; j < ends.length; j++) {
    const a = ends[i], c = ends[j];
    if (a !== c && Math.hypot(a[0] - c[0], a[1] - c[1]) <= JOIN) {
      const m = [(a[0] + c[0]) / 2, (a[1] + c[1]) / 2];
      a[0] = c[0] = m[0];
      a[1] = c[1] = m[1];
    }
  }
  const tex = [], svg = [], labs = [];
  const P = (x, y) => [x * SVG_PX_PER_CM, y * SVG_PX_PER_CM];
  const pt = p => `(${f2(X(p[0]))}, ${f2(-Y(p[1]))})`;
  const sp = p => P(X(p[0]), Y(p[1])).map(f2).join(',');
  for (const p of u.prims) {
    const arr = p.arrowEnd && p.arrowStart ? '<->' : p.arrowEnd ? '->' : p.arrowStart ? '<-' : '';
    const mk = (p.arrowEnd ? ' marker-end="url(#ah)"' : '') + (p.arrowStart ? ' marker-start="url(#ah)"' : '');
    const opt = arr ? `[${arr}]` : '';
    if (p.kind === 'line') {
      let [a, z] = p.pts;
      // nearly horizontal or vertical lines are made exactly so
      const ang = Math.abs(Math.atan2(z[1] - a[1], z[0] - a[0]) * 180 / Math.PI);
      if (ang < 6 || ang > 174) z = [z[0], a[1]];
      else if (Math.abs(ang - 90) < 6) z = [a[0], z[1]];
      p.pts[1] = z;
      tex.push(`  \\draw${opt} ${pt(a)} -- ${pt(z)};`);
      svg.push(`<path class="arrow" d="M${sp(a)} L${sp(z)}"${mk}/>`);
    } else if (p.kind === 'ellipse' || p.kind === 'circle') {
      const c = [p.cx, p.cy];
      const round = p.rx / p.ry > 0.85 && p.rx / p.ry < 1.18;
      const rx = p.rx * CM_PER_UNIT, ry = p.ry * CM_PER_UNIT;
      tex.push(round ? `  \\draw ${pt(c)} circle [radius=${f2((rx + ry) / 2)}];` : `  \\draw ${pt(c)} ellipse [x radius=${f2(rx)}, y radius=${f2(ry)}];`);
      const [px, py] = P(X(p.cx), Y(p.cy));
      svg.push(round ? `<circle cx="${f2(px)}" cy="${f2(py)}" r="${f2(((rx + ry) / 2) * SVG_PX_PER_CM)}"/>` : `<ellipse cx="${f2(px)}" cy="${f2(py)}" rx="${f2(rx * SVG_PX_PER_CM)}" ry="${f2(ry * SVG_PX_PER_CM)}"/>`);
    } else if (p.kind === 'rect') {
      const a = [p.cx - p.rx, p.cy - p.ry], z = [p.cx + p.rx, p.cy + p.ry];
      tex.push(`  \\draw ${pt(a)} rectangle ${pt(z)};`);
      const [ax, ay] = P(X(a[0]), Y(a[1]));
      svg.push(`<rect x="${f2(ax)}" y="${f2(ay)}" width="${f2(2 * p.rx * CM_PER_UNIT * SVG_PX_PER_CM)}" height="${f2(2 * p.ry * CM_PER_UNIT * SVG_PX_PER_CM)}"/>`);
    } else if (p.kind === 'diamond') {
      const q = [[p.cx, p.cy - p.ry], [p.cx + p.rx, p.cy], [p.cx, p.cy + p.ry], [p.cx - p.rx, p.cy]];
      tex.push(`  \\draw ${q.map(pt).join(' -- ')} -- cycle;`);
      svg.push(`<path d="M${q.map(sp).join(' L')} Z"/>`);
    } else if (p.kind === 'polyline') {
      tex.push(`  \\draw${opt} ${p.pts.map(pt).join(' -- ')};`);
      svg.push(`<path class="arrow" d="M${p.pts.map(sp).join(' L')}"${mk}/>`);
    } else {
      tex.push(`  \\draw${opt} plot[smooth, tension=0.6] coordinates {${p.pts.map(pt).join(' ')}};`);
      const q = p.pts.map(x => P(X(x[0]), Y(x[1])));
      let d = `M${f2(q[0][0])},${f2(q[0][1])}`;
      for (let i = 1; i < q.length; i++) {
        const m = i < q.length - 1 ? [(q[i][0] + q[i + 1][0]) / 2, (q[i][1] + q[i + 1][1]) / 2] : q[i];
        d += ` Q${f2(q[i][0])},${f2(q[i][1])} ${f2(m[0])},${f2(m[1])}`;
      }
      svg.push(`<path class="arrow" d="${d}"${mk}/>`);
    }
  }
  for (const l of u.labels) {
    const c = [(l.box[0] + l.box[2]) / 2, (l.box[1] + l.box[3]) / 2];
    tex.push(`  \\node at ${pt(c)} {${labelTex(ctx, l)}};`);
    labs.push(lbl(X(c[0]), Y(c[1]), labelHtml(ctx, l), 'c'));
  }
  const Wcm = (b[2] - b[0]) * CM_PER_UNIT + 2 * pad, Hcm = (b[3] - b[1]) * CM_PER_UNIT + 2 * pad;
  const latex = `\\begin{center}\n\\begin{tikzpicture}[semithick, line cap=round, line join=round, >=Stealth]\n${tex.join('\n')}\n\\end{tikzpicture}\n\\end{center}`;
  return { latex, html: svgWrap(Wcm, Hcm, svg.join(''), labs.join('')) };
}

// ---- LaTeX typed in by hand (a unit override): math, a few text commands, else shown as code
function freeHtml(src, ctx) {
  const s = src.trim();
  if (/\\begin\{(tikzpicture|tabular)\}/.test(s)) return `<pre class="srcblock">${esc(s)}</pre>`;
  const blocks = s.split(/\n\s*\n/);
  return blocks.map(bl => {
    const sec = /^\\(sub)*section\*?\{(.*)\}$/.exec(bl.trim());
    if (sec) return `<h2>${inlineHtml(sec[2], ctx)}</h2>`;
    const disp = /^\\\[([\s\S]*)\\\]$/.exec(bl.trim()) || /^\\begin\{(?:align|equation|gather)\*?\}([\s\S]*)\\end\{(?:align|equation|gather)\*?\}$/.exec(bl.trim());
    if (disp) return `<div class="display">${ctx.o.math(/&/.test(disp[1]) ? `\\begin{aligned}${disp[1]}\\end{aligned}` : disp[1], true)}</div>`;
    return `<p>${inlineHtml(bl.replace(/\\item\s*/g, '• ').replace(/\\(begin|end)\{(itemize|enumerate)\}/g, ''), ctx)}</p>`;
  }).join('\n');
}

// ------------------------------------------------------------------ the whole document
export function wrapDocument(body, o) {
  const de = o.lang === 'de';
  const usesTikz = /\\begin\{tikzpicture\}/.test(body);
  const usesAutomata = /\\node\[[^\]]*\bstate\b/.test(body);
  const env = new Set([...body.matchAll(/\\begin\{(definition|theorem|lemma|corollary|example|remark|note)\}/g)].map(m => m[1]));
  const names = Object.fromEntries(ENVS.map(e => [e.env, de ? e.de : e.en]));
  const thm = [];
  for (const style of ['plain', 'definition', 'remark']) {
    const list = [...env].filter(e => THEOREM_STYLE[e] === style);
    if (!list.length) continue;
    thm.push(`\\theoremstyle{${style}}`);
    for (const e of list) thm.push(`\\newtheorem{${e}}{${names[e]}}`);
  }
  const usesCode = /\\begin\{lstlisting\}/.test(body);
  // Pixel mode: MinecrafTeX (github.com/ChattelionLuo/MinecrafTeX) for text and math; needs LuaLaTeX
  // and brings unicode-math, so the pdfLaTeX font packages and amssymb stay out.
  const fonts = o.pixel
    ? ['% Pixel font MinecrafTeX: typeset with lualatex (Paigares puts minecraftex.sty and the fonts next to this file)', '\\usepackage{amsmath,amsthm}', '\\usepackage[scale=1.25,fontpath=./]{minecraftex}']
    : ['\\usepackage[utf8]{inputenc}', '\\usepackage[T1]{fontenc}', '\\usepackage{lmodern}', '\\usepackage{amsmath,amssymb,amsthm}'];
  const pre = [
    '% Made with Paigares from handwritten notes.',
    `\\documentclass[11pt,a4paper]{article}`,
    ...fonts.slice(0, o.pixel ? 0 : 2),
    `\\usepackage[${de ? 'ngerman' : 'english'}]{babel}`,
    ...fonts.slice(o.pixel ? 0 : 2),
    '\\usepackage{microtype}',
    '\\usepackage[margin=2.5cm]{geometry}',
    '\\usepackage{booktabs}',
    ...(usesTikz ? ['\\usepackage{tikz}', `\\usetikzlibrary{arrows.meta${usesAutomata ? ',automata' : ''}}`] : []),
    ...(usesCode ? ['\\usepackage{listings}', String.raw`\lstset{basicstyle=\ttfamily\small, columns=fullflexible, keepspaces=true, breaklines=true, frame=single, framerule=0.4pt, xleftmargin=0.5em, xrightmargin=0.5em, literate={ä}{{\"a}}1 {ö}{{\"o}}1 {ü}{{\"u}}1 {Ä}{{\"A}}1 {Ö}{{\"O}}1 {Ü}{{\"U}}1 {ß}{{\ss}}1}`] : []),
    '\\setlength{\\parindent}{0pt}',
    '\\setlength{\\parskip}{0.6em}',
    ...thm,
    '',
    `\\title{${cleanText(o.title || (de ? 'Mitschrift' : 'Notes'))}}`,
    `\\author{${cleanText(o.author || '')}}`,
    `\\date{${o.date ? cleanText(o.date) : '\\today'}}`,
    '',
    '\\begin{document}',
    '\\maketitle',
    '',
  ];
  return pre.join('\n') + body + '\n\n\\end{document}\n';
}
