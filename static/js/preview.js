// The typeset preview of a page, and the editor for one unit: its readings line by line or cell by
// cell, what kind of thing it is, and its LaTeX by hand.
import { esc } from './latex.js';
import { frame, inkBox, drawPiece, textSize } from './raster.js';

const TYPE_NAME = { text: 'Text', table: 'Tabelle', graph: 'Graph / Automat', sketch: 'Skizze', rule: 'Trennlinie' };
const AS_OPTIONS = {
  text: [['', 'Text (automatisch)'], ['math', 'Formel'], ['code', 'Programmcode'], ['ink', 'Freihand-Zeichnung']],
  table: [['', 'Tabelle (automatisch)'], ['ink', 'Freihand-Zeichnung']],
  graph: [['', 'Graph (automatisch)'], ['ink', 'Freihand-Zeichnung']],
  sketch: [['', 'Skizze (automatisch)'], ['ink', 'Freihand-Zeichnung']],
  rule: [['', 'Trennlinie']],
};
const MODEL_NAME = { text: 'Textmodell', math: 'Formelmodell', hand: 'von Hand' };

// ------------------------------------------------------------------ preview
export class Preview {
  constructor(el, { select }) {
    this.el = el;
    this.select = select;
    this.nodes = new Map(); // unit key -> { el, html }
    this.selected = null;
    el.addEventListener('click', e => {
      const u = e.target.closest('.u');
      if (u) this.select(u.dataset.key === this.selected ? null : u.dataset.key);
    });
  }
  render(units, { empty } = {}) {
    const seen = new Set();
    let prev = null;
    for (const u of units) {
      seen.add(u.key);
      let n = this.nodes.get(u.key);
      if (!n) {
        const el = document.createElement('section');
        el.className = 'u';
        el.dataset.key = u.key;
        n = { el, html: null };
        this.nodes.set(u.key, n);
      }
      if (n.html !== u.html) {
        n.el.innerHTML = u.html;
        n.html = u.html;
      }
      n.el.dataset.type = u.type;
      n.el.classList.toggle('on', u.key === this.selected);
      const want = prev ? prev.nextSibling : this.el.firstChild;
      if (want !== n.el) this.el.insertBefore(n.el, want);
      prev = n.el;
    }
    for (const [k, n] of this.nodes) if (!seen.has(k)) { n.el.remove(); this.nodes.delete(k); }
    let e = this.el.querySelector(':scope > .empty');
    if (!units.length) {
      if (!e) {
        e = document.createElement('div');
        e.className = 'empty';
        this.el.append(e);
      }
      e.innerHTML = empty || '';
    } else if (e) e.remove();
  }
  setSelected(key, scroll) {
    this.selected = key;
    for (const [k, n] of this.nodes) n.el.classList.toggle('on', k === key);
    const n = key && this.nodes.get(key);
    if (n && scroll) n.el.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }
}

// ------------------------------------------------------------------ editor
// A small picture of a piece's strokes, for the editor rows.
function thumb(strokes, S, h = 34) {
  const box = inkBox(strokes);
  const f = frame(box, textSize(box, S), { symbol: h * 0.42, margin: 0.3, minArea: 0, maxArea: 1e9 });
  const c = document.createElement('canvas');
  const dpr = window.devicePixelRatio || 1;
  c.width = Math.ceil(f.w * dpr);
  c.height = Math.ceil(f.h * dpr);
  c.style.width = f.w + 'px';
  c.style.height = f.h + 'px';
  const ctx = c.getContext('2d');
  ctx.scale(dpr, dpr);
  drawPiece(ctx, strokes, { ...f, lw: Math.max(1.2, f.lw * 0.8) });
  c.className = 'thumb';
  return c;
}

export class Editor {
  constructor(el, cb) {
    this.el = el;
    this.cb = cb; // { edit(rkey, latex|null), reread(job, mode), setType(unit, as), setOverride(unit, latex|null), close(), math(m) }
    this.unit = null;
  }
  close() {
    this.unit = null;
    this.el.hidden = true;
    this.el.innerHTML = '';
  }
  // ctx: { unit, built (the unit's latex/html), pieces: [{ job, result, state, error, label }], as, override }
  // The app calls open() when another unit is selected and update() when readings change.
  open(ctx) {
    this.unit = ctx.unit;
    this.ctx = ctx;
    const u = ctx.unit;
    this.el.hidden = false;
    const opts = (AS_OPTIONS[u.type] || []).map(([v, t]) => `<option value="${v}"${(ctx.as || '') === v ? ' selected' : ''}>${t}</option>`).join('');
    const size = u.type === 'table' ? ` ${u.nrow} × ${u.ncol}` : u.type === 'text' ? ` · ${u.lines.length} ${u.lines.length === 1 ? 'Zeile' : 'Zeilen'}` : u.type === 'graph' ? ` · ${u.nodes.length} Knoten, ${u.edges.filter(e => !e.initial).length} Kanten` : '';
    this.el.innerHTML = `
      <header>
        <span class="dot t-${u.type}"></span>
        <b>${TYPE_NAME[u.type] || u.type}</b><span class="muted">${size}</span>
        <select class="as" title="Was ist das?">${opts}</select>
        <span class="grow"></span>
        <button class="ghost" data-a="tex" title="LaTeX dieser Einheit selbst schreiben">LaTeX…</button>
        <button class="ghost icon" data-a="close" title="Schließen (Esc)">✕</button>
      </header>
      <div class="rows"></div>
      <div class="override" ${ctx.override != null ? '' : 'hidden'}>
        <textarea spellcheck="false" rows="6"></textarea>
        <div class="row"><span class="muted">Eigenes LaTeX ersetzt diese Einheit, solange sich die Handschrift nicht ändert.</span><span class="grow"></span>
        <button class="ghost" data-a="reset">Zurücksetzen</button><button data-a="apply">Übernehmen</button></div>
      </div>`;
    const rows = this.el.querySelector('.rows');
    if (u.type === 'table') rows.classList.add('grid'), (rows.style.gridTemplateColumns = `repeat(${u.ncol}, minmax(0, 1fr))`);
    if (!ctx.pieces.length) rows.innerHTML = `<p class="muted">${u.type === 'rule' ? 'Eine Linie über die ganze Breite.' : 'Hier gibt es nichts zu lesen: die Zeichnung wird als TikZ übernommen.'}</p>`;
    for (const p of ctx.pieces) rows.append(this.row(p, u.type === 'table'));
    const ta = this.el.querySelector('textarea');
    ta.value = ctx.override ?? ctx.built.latex;
    this.el.querySelector('.as').addEventListener('change', e => this.cb.setType(u, e.target.value || null));
    this.el.querySelector('header').addEventListener('click', e => {
      const a = e.target.closest('[data-a]')?.dataset.a;
      if (a === 'close') this.cb.close();
      if (a === 'tex') {
        const ov = this.el.querySelector('.override');
        ov.hidden = !ov.hidden;
        if (!ov.hidden) { ta.value = this.ctx.override ?? this.ctx.built.latex; ta.focus(); }
      }
    });
    this.el.querySelector('.override').addEventListener('click', e => {
      const a = e.target.closest('[data-a]')?.dataset.a;
      if (a === 'apply') this.cb.setOverride(u, ta.value);
      if (a === 'reset') { this.cb.setOverride(u, null); this.el.querySelector('.override').hidden = true; }
    });
  }
  row(p, compact) {
    const r = document.createElement('div');
    r.className = 'piece' + (compact ? ' compact' : '');
    r.dataset.rkey = p.job.rkey;
    if (!compact) r.append(thumb(p.job.strokes, p.job.S));
    const inp = document.createElement('input');
    inp.type = 'text';
    inp.spellcheck = false;
    inp.dataset.rkey = p.job.rkey;
    inp.value = p.result ? p.result.latex : '';
    inp.placeholder = p.state === 'error' ? 'konnte nicht gelesen werden' : 'wird gelesen …';
    inp.title = p.label || '';
    let t = 0;
    inp.addEventListener('input', () => {
      clearTimeout(t);
      t = setTimeout(() => this.cb.edit(p.job.rkey, inp.value), 180);
    });
    const meta = document.createElement('div');
    meta.className = 'meta';
    meta.innerHTML = this.metaHtml(p);
    meta.addEventListener('click', e => {
      const m = e.target.closest('[data-mode]')?.dataset.mode;
      if (m) this.cb.reread(p.job, m);
    });
    r.append(inp, meta);
    return r;
  }
  metaHtml(p) {
    const st = p.state === 'reading' ? '<span class="spin"></span>' : p.state === 'queued' ? '<span class="muted">wartet</span>' : p.state === 'error' ? `<span class="err" title="${esc(p.error || '')}">Fehler</span>` : '';
    const who = p.result ? `<span class="badge">${MODEL_NAME[p.result.model] || ''}</span>` : '';
    const again = p.job.kind === 'code' ? '<button class="ghost small" data-mode="auto" title="Nochmal lesen">↻</button>'
      : '<button class="ghost small" data-mode="text" title="Als Text lesen">Abc</button><button class="ghost small" data-mode="math" title="Als Formel lesen">∑</button>';
    return `${st}${who}${again}`;
  }
  update(ctx) {
    this.ctx = ctx;
    for (const p of ctx.pieces) {
      const row = this.el.querySelector(`.piece[data-rkey="${CSS.escape(p.job.rkey)}"]`);
      if (!row) continue;
      row.querySelector('.meta').innerHTML = this.metaHtml(p);
      const inp = row.querySelector('input');
      if (document.activeElement !== inp && p.result && inp.value !== p.result.latex) inp.value = p.result.latex;
    }
  }
}
