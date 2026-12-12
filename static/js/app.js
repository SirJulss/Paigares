// Paigares: write by hand, get LaTeX. Ties the sheet, the analysis, the reader and the preview together.
import { analyze } from './analysis.js';
import { buildDocument, esc } from './latex.js';
import { Sheet } from './sheet.js';
import { Reader } from './reader.js';
import { Preview, Editor } from './preview.js';
import * as ink from './ink.js';
import { ID_STEP, canon, mergeNotebook, nextStrokeId } from './merge.js';

const $ = s => document.querySelector(s);
const $$ = s => [...document.querySelectorAll(s)];

// Where this page runs: in the app (its own server on this device), or in a browser, on this
// computer or (a home server's pages) on another one.
const ENV = {
  app: !!window.__TAURI__ || new URLSearchParams(location.search).get('shell') === 'app',
  android: /Android/i.test(navigator.userAgent),
  remote: !['127.0.0.1', 'localhost', '[::1]', '::1'].includes(location.hostname),
};
document.body.classList.toggle('android', ENV.android);
document.body.classList.toggle('remote', ENV.remote);

async function api(method, path, body, raw = false) {
  const r = await fetch(path, {
    method,
    headers: raw ? { 'Content-Type': 'application/pdf' } : body !== undefined ? { 'Content-Type': 'application/json' } : {},
    body: raw ? body : body !== undefined ? JSON.stringify(body) : undefined,
  });
  const data = await r.json().catch(() => ({}));
  if (r.status === 401 && ENV.remote) showLogin();
  if (!r.ok) throw Object.assign(new Error(data.error || `Error ${r.status}`), { status: r.status, data });
  return data;
}
// a short message; with an action, a button next to it (e.g. Undo)
function toast(msg, ms = 3500, action = null) {
  if (!$('#login').hidden) return; // the login page says what is needed
  const t = $('#toast');
  t.textContent = msg;
  if (action) {
    const b = Object.assign(document.createElement('button'), { className: 'ghost small', textContent: action.label });
    b.addEventListener('click', () => { t.hidden = true; action.run(); });
    t.append(' ', b);
  }
  t.hidden = false;
  clearTimeout(toast.t);
  if (ms) toast.t = setTimeout(() => (t.hidden = true), ms);
}
// A PDF or a link outside this page: the app hands it to the system (the browser, a PDF viewer);
// a browser opens a tab.
function openOutside(url) {
  const href = new URL(url, location.href).href;
  const invoke = window.__TAURI__?.core?.invoke;
  if (invoke) return invoke('open_external', { url: href }).catch(e => toast('Could not open it: ' + e));
  window.open(href, '_blank', 'noopener');
}
const debounce = (f, ms) => { let t = 0; return (...a) => { clearTimeout(t); t = setTimeout(() => f(...a), ms); }; };
const newPageId = () => 'p' + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
const fileUrl = name => `/api/notebooks/${S.slug}/files/${name}`;
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;
// The language of the notes (LaTeX babel and environment names, the hint to the text model), for a
// notebook that does not say: German if the browser is set to German, else English.
const defaultLang = () => ((navigator.language || '').toLowerCase().startsWith('de') ? 'de' : 'en');
const defaultSettings = () => ({ lang: defaultLang(), tableStyle: 'booktabs', pixel: false, paper: 'grid', format: 'a4' });

// ------------------------------------------------------------------ preferences (this computer)
const PREFS_KEY = 'paigares.prefs';
const OLD_PREFS_KEY = 'kladde.prefs'; // what they were saved as before the rename
const prefs = {
  fingerDraws: false, showPreview: true, split: 0.58, tool: 'pen', theme: 'system', drawer: false,
  brush: { pen: { type: 'pen', color: null, width: null }, pencil: { color: null, width: null }, marker: { color: ink.MARKER_COLORS[0].hex, width: null } },
  eraser: { mode: 'stroke', size: 14 }, customColors: [],
  ...JSON.parse(localStorage.getItem(PREFS_KEY) || localStorage.getItem(OLD_PREFS_KEY) || '{}'),
};
const savePrefs = () => localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
for (const t of ['pen', 'pencil', 'marker']) prefs.brush[t] = { color: t === 'marker' ? ink.MARKER_COLORS[0].hex : null, width: null, ...(prefs.brush[t] || {}) };
prefs.eraser = { mode: 'stroke', size: 14, ...(prefs.eraser || {}) };
const COVERS = ['#2f6f6a', '#3b6fb6', '#b3413a', '#c27c1a', '#7a3db0', '#2f8a57', '#5b6270', '#c2577f'];

// ------------------------------------------------------------------ state
const S = {
  nb: null, slug: null, rev: 0, cur: null,
  pageCache: new Map(), // page id -> { cache, ver, res }
  unitPage: new Map(), // unit key -> page
  unitInfo: new Map(), // page id -> { units, status, types } for the sheet's margin chips
  doc: null, sel: null, selPage: null, selBox: null,
  dirtyPages: new Map(), metaDirty: false, saving: false, again: false, saveTimer: 0,
  pdfFor: null, tab: 'preview', frame: 0, statusFrame: 0, models: null, jump: null,
};
const dirty = () => S.metaDirty || S.dirtyPages.size > 0;
const curPage = () => S.cur || S.nb?.pages[0];
const pageIx = pg => S.nb.pages.indexOf(pg);

// ------------------------------------------------------------------ math in the preview (KaTeX)
const mcache = new Map();
function math(m, display) {
  const px = !!S.nb?.settings?.pixel;
  const k = (display ? 'D' : 'I') + (px ? 'P' : '') + m;
  let h = mcache.get(k);
  if (h == null) {
    try {
      h = window.katex.renderToString(m, { displayMode: display, throwOnError: false, strict: 'ignore', output: px ? 'mathml' : 'html', trust: false });
    } catch {
      h = `<code class="err">${esc(m)}</code>`;
    }
    if (mcache.size > 4000) mcache.clear();
    mcache.set(k, h);
  }
  return h;
}

// ------------------------------------------------------------------ analysis and building
const inLatex = pg => pg.latex !== false;
function analysisOf(pg) {
  let pc = S.pageCache.get(pg.id);
  if (!pc) S.pageCache.set(pg.id, (pc = { cache: new Map(), ver: -1, res: null }));
  if (pc.ver !== (pg._ver || 0) || !pc.res) {
    if (pc.cache.size > 600) pc.cache.clear();
    pc.res = inLatex(pg) ? analyze(pg.strokes.filter(ink.isWriting), { cache: pc.cache }) : { S: 30, units: [], pieces: [] };
    pc.ver = pg._ver || 0;
  }
  return pc.res;
}
const area = b => Math.max(1, (b[2] - b[0]) * (b[3] - b[1]));
const overlap = (a, b) => Math.max(0, Math.min(a[2], b[2]) - Math.max(a[0], b[0])) * Math.max(0, Math.min(a[3], b[3]) - Math.max(a[1], b[1])) / Math.min(area(a), area(b));
// "this is code / a formula / a freehand drawing" sticks to the place it was said for, not to the exact strokes
function typesFor(pg, units) {
  const m = new Map();
  for (const u of units) {
    const e = (pg.unitTypes || []).find(t => overlap(t.area, u.box) >= 0.5);
    if (e) m.set(u.key, e.as);
  }
  return m;
}
const rkeyOf = (piece, as) => (as === 'code' ? 'code:' : '') + piece.key;

function build() {
  const units = [], results = {}, overrides = {}, unitTypes = {}, strokes = new Map();
  const jobs = [];
  S.unitPage.clear();
  const cur = curPage();
  for (const pg of S.nb.pages) {
    if (!inLatex(pg)) continue;
    const res = analysisOf(pg);
    const types = typesFor(pg, res.units);
    pg._types = types;
    const byId = new Map(pg.strokes.map(s => [s.id, s]));
    for (const u of res.units) { units.push(u); S.unitPage.set(u.key, pg); }
    for (const [k, v] of types) unitTypes[k] = v;
    Object.assign(overrides, pg.overrides || {});
    for (const st of pg.strokes) strokes.set(st.id, st);
    for (const p of res.pieces) {
      const as = types.get(p.unit);
      if (as === 'ink' || (pg.overrides || {})[p.unit] != null) continue;
      const rk = rkeyOf(p, as);
      const r = pg.results[rk];
      if (r) { results[p.key] = r; continue; }
      const st = p.ids.map(id => byId.get(id)).filter(Boolean);
      if (!st.length) continue;
      jobs.push({ rkey: rk, kind: as === 'code' ? 'code' : p.kind, strokes: st, S: p.S, newest: Math.max(...st.map(s => s.t || 0)), prio: pg === cur ? 1 : 0, page: pg.id, unit: p.unit });
    }
  }
  const set = S.nb.settings || {};
  S.doc = buildDocument(units, results, { ...set, title: S.nb.title, overrides, unitTypes, strokes, math });
  return jobs;
}

// ------------------------------------------------------------------ refresh: after every change
function schedule() {
  if (S.frame) return;
  S.frame = requestAnimationFrame(() => { S.frame = 0; refresh(); });
}
function refresh() {
  if (!S.nb) return;
  const jobs = build();
  // keep the selection on the same place when its strokes changed
  if (S.sel && S.selPage) {
    const res = analysisOf(S.selPage);
    if (!res.units.some(u => u.key === S.sel)) {
      const near = S.selBox && res.units.find(u => overlap(u.box, S.selBox) >= 0.5);
      select(near ? near.key : null, near ? S.selPage : null, null);
    }
  }
  showPreview();
  reader.sync(S.readOnly ? [] : jobs); // calls back into refreshStatus; a read-only server reads nothing
  if (S.tab === 'tex') showTex();
  S.unitInfo.clear();
  sheet.redraw();
  updatePageBar();
}
function showPreview() {
  const pg = curPage();
  if (!pg || !S.doc) return;
  const mine = S.doc.units.filter(u => S.unitPage.get(u.key) === pg);
  preview.render(mine, { empty: inLatex(pg) ? EMPTY_PAGE : PDF_PAGE });
}
function unitStatus(pg) {
  const res = analysisOf(pg), m = new Map();
  for (const u of res.units) m.set(u.key, 'done');
  for (const p of res.pieces) {
    const st = reader.state(rkeyOf(p, pg._types?.get(p.unit)));
    const cur = m.get(p.unit);
    if (st === 'error') m.set(p.unit, 'error');
    else if ((st === 'reading' || st === 'queued') && cur !== 'error') m.set(p.unit, 'reading');
  }
  return m;
}
function unitInfo(pg) {
  if (!S.nb || !inLatex(pg)) return null;
  let i = S.unitInfo.get(pg.id);
  if (!i) {
    const res = analysisOf(pg);
    i = { units: res.units, status: unitStatus(pg), types: pg._types || new Map() };
    S.unitInfo.set(pg.id, i);
  }
  return i;
}
function refreshStatus() {
  if (S.statusFrame) return;
  S.statusFrame = requestAnimationFrame(() => {
    S.statusFrame = 0;
    if (!S.nb) return;
    S.unitInfo.clear();
    sheet.redraw();
    if (S.sel) {
      const ctx = editorCtx(S.sel);
      if (ctx) editor.update(ctx);
    }
    showModelStatus();
  });
}

// ------------------------------------------------------------------ selection and the editor
function select(key, pg, from) {
  S.sel = key;
  S.selPage = key ? pg : null;
  const u = key && pg && analysisOf(pg).units.find(u => u.key === key);
  S.selBox = u ? u.box : null;
  sheet.setSelectedUnit(u ? key : null, pg, from === 'preview');
  preview.setSelected(key, from === 'sheet');
  if (!key || !u || S.readOnly) return editor.close();
  if (S.tab !== 'preview') setTab('preview');
  if (!prefs.showPreview) togglePreview(true);
  editor.open(editorCtx(key));
}
function editorCtx(key) {
  const pg = S.selPage;
  if (!pg) return null;
  const res = analysisOf(pg);
  const u = res.units.find(u => u.key === key);
  if (!u) return null;
  const as = pg._types?.get(key) || null;
  const byId = new Map(pg.strokes.map(s => [s.id, s]));
  const pieces = as === 'ink' ? [] : res.pieces.filter(p => p.unit === key).map(p => {
    const rk = rkeyOf(p, as);
    const st = p.ids.map(id => byId.get(id)).filter(Boolean);
    return {
      job: { rkey: rk, kind: as === 'code' ? 'code' : p.kind, strokes: st, S: p.S, newest: 0, page: pg.id, unit: key },
      result: pg.results[rk], state: reader.state(rk), error: reader.errors.get(rk),
    };
  });
  const built = S.doc.units.find(x => x.key === key) || { latex: '', html: '' };
  return { unit: u, built, pieces, as, override: (pg.overrides || {})[key] ?? null };
}

// ------------------------------------------------------------------ saving: only the pages that changed
function changed(pg, analysisToo = true) {
  if (pg) {
    if (analysisToo) pg._ver = (pg._ver || 0) + 1;
    pg._v = (pg._v || 0) + 1;
    S.dirtyPages.set(pg.id, pg._v);
    thumbsStale(pg);
  } else S.metaDirty = true;
  setSaveState('…');
  clearTimeout(S.saveTimer);
  S.saveTimer = setTimeout(save, 1000);
  schedule();
}
// LaTeX to searchable words
function plainText(s) {
  return String(s || '')
    .replace(/\\[dt]?frac\{([^{}]*)\}\{([^{}]*)\}/g, '$1/$2')
    .replace(/\\(left|right|big|Big|bigg|quad|qquad|[,;:!])/g, ' ')
    .replace(/\\([A-Za-z]+)\*?/g, (m, w) => (/^(text|textbf|textit|emph|mathrm|mathbf|mathit|mathcal|mathbb|operatorname|underline|overline|section|subsection|item|begin|end)$/.test(w) ? ' ' : ' ' + w + ' '))
    .replace(/[{}$^_\\&~]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}
// what the server's search reads: the recognised text of every piece on the page, with where it is
function searchIndex(pg) {
  if (!inLatex(pg)) return [];
  const res = analysisOf(pg), byId = new Map(pg.strokes.map(s => [s.id, s])), out = [];
  const over = pg.overrides || {};
  for (const u of res.units) if (over[u.key] != null) out.push({ t: plainText(over[u.key]), bb: u.box.map(Math.round) });
  for (const p of res.pieces) {
    if (over[p.unit] != null) continue;
    const r = pg.results[rkeyOf(p, pg._types?.get(p.unit))];
    if (!r || !r.latex) continue;
    const sts = p.ids.map(id => byId.get(id)).filter(Boolean);
    const bb = sts.reduce((b, s) => [Math.min(b[0], s.box[0]), Math.min(b[1], s.box[1]), Math.max(b[2], s.box[2]), Math.max(b[3], s.box[3])], [Infinity, Infinity, -Infinity, -Infinity]);
    const t = plainText(r.latex);
    if (t) out.push({ t, bb: sts.length ? bb.map(Math.round) : null });
  }
  return out;
}
function serializePage(pg) {
  // drop readings nothing refers to any more, beyond a few hundred kept for undo
  const live = new Set(analysisOf(pg).pieces.flatMap(p => [p.key, 'code:' + p.key]));
  const dead = Object.entries(pg.results).filter(([k]) => !live.has(k)).sort((a, b) => (b[1].at || 0) - (a[1].at || 0));
  for (const [k] of dead.slice(300)) delete pg.results[k];
  return JSON.parse(JSON.stringify({ ...pg, index: searchIndex(pg) }, (k, v) => (k === 'box' || k.startsWith('_') ? undefined : v)));
}
async function save() {
  if (!S.nb || S.readOnly) return;
  if (S.saving) { S.again = true; return; }
  clearTimeout(S.saveTimer);
  if (!dirty()) return;
  S.saving = true;
  if (S.frame) { cancelAnimationFrame(S.frame); S.frame = 0; refresh(); }
  const slug = S.slug, sent = new Map(S.dirtyPages), pages = {};
  for (const [id] of sent) {
    const pg = S.nb.pages.find(p => p.id === id);
    if (pg) pages[id] = serializePage(pg);
  }
  const body = {
    rev: S.rev, order: S.nb.pages.map(p => p.id), pages, tex: S.doc?.tex || '',
    meta: { title: S.nb.title, settings: S.nb.settings, nextId: S.nb.nextId },
  };
  S.metaDirty = false;
  try {
    const r = await api('PUT', `/api/notebooks/${slug}`, body);
    if (slug === S.slug) {
      S.rev = r.rev;
      for (const [id, v] of sent) if (S.dirtyPages.get(id) === v) S.dirtyPages.delete(id);
      S.base.title = body.meta.title;
      S.base.settings = structuredClone(body.meta.settings);
      S.base.order = body.order;
      for (const id in pages) S.base.pages.set(id, pages[id]);
    }
    setSaveState(dirty() ? '…' : 'Saved');
  } catch (e) {
    S.metaDirty = true;
    if (e.status === 409) {
      // saved elsewhere in the meantime: bring the changes made here onto that version and save again
      try {
        if (slug === S.slug) await rebase(slug);
        S.again = dirty();
        return;
      } catch (err) {
        setSaveState('Not saved');
        toast('Could not merge with the newer version: ' + err.message);
      }
    } else {
      setSaveState('Not saved');
      toast('Could not save: ' + e.message);
    }
    setTimeout(() => dirty() && save(), 4000);
  } finally {
    S.saving = false;
    if (S.again) { S.again = false; save(); }
  }
}
function setSaveState(t) { $('#savestate').textContent = t; }
document.addEventListener('visibilitychange', () => { if (document.hidden && dirty()) save(); });
window.addEventListener('beforeunload', e => { if (dirty() || S.saving) { save(); e.preventDefault(); } });

// ------------------------------------------------------------------ the sheet, the reader, the preview
const sheet = new Sheet($('#sheet'), {
  change: pg => changed(pg, true),
  current: pg => { if (S.nb && pg !== S.cur) { S.cur = pg; showPreview(); updatePageBar(); markThumb(); } },
  select: (key, pg) => select(key, pg, 'sheet'),
  pen: down => { S.penDown = down; reader.setHold(down); },
  nextId: () => { const id = S.nb.nextId; S.nb.nextId += ID_STEP; return id; },
  units: pg => unitInfo(pg),
  background: (pg, px) => import('./pdf.js').then(m => m.renderPage(fileUrl(pg.bg.file), pg.bg.page, px)),
  history: () => { $('#undo').disabled = !sheet.undoStack.length; $('#redo').disabled = !sheet.redoStack.length; },
  addPage: () => addPage(S.nb.pages.length),
  wantTool: t => setTool(t),
});
const reader = new Reader({
  onResult(rkey, data, job) {
    const pg = S.nb?.pages.find(p => p.id === job.page);
    if (!pg) return;
    pg.results[rkey] = { latex: data.latex, model: data.model, at: Date.now() };
    changed(pg, false);
  },
  onState: refreshStatus,
  lang: () => S.nb?.settings?.lang,
});
const preview = new Preview($('#preview'), { select: key => select(key, S.unitPage.get(key), 'preview') });
const editor = new Editor($('#editor'), {
  edit(rkey, latex) {
    S.selPage.results[rkey] = { latex, model: 'hand', at: Date.now(), edited: true };
    changed(S.selPage, false);
  },
  reread(job, mode) { reader.retry({ ...job, strokes: job.strokes }, mode); },
  setType(u, as) {
    const pg = S.selPage;
    pg.unitTypes = (pg.unitTypes || []).filter(t => overlap(t.area, u.box) < 0.5);
    if (as) pg.unitTypes.push({ area: u.box.map(v => Math.round(v)), as });
    changed(pg, false);
    refresh();
    editor.open(editorCtx(u.key));
  },
  setOverride(u, latex) {
    const pg = S.selPage;
    pg.overrides ||= {};
    if (latex == null || !latex.trim()) delete pg.overrides[u.key];
    else pg.overrides[u.key] = latex;
    changed(pg, false);
    refresh();
    editor.open(editorCtx(u.key));
  },
  close: () => select(null, null, null),
});

const EMPTY_PAGE = `<div class="hint">
  <p><b>Just start writing.</b> What you write shows up here as LaTeX as soon as you lift the pen for a moment.</p>
  <ul>
    <li><b>Heading:</b> underline it or write it larger, “2.1” in front makes a subsection</li>
    <li><b>List:</b> a dot or a dash at the start of the line, “1.” or “a)” for a numbered list</li>
    <li><b>Definition, Theorem, Lemma, Proof, Example</b> (or Def., Satz, Beweis, Bsp.): as the first word of the line</li>
    <li><b>Table:</b> draw the lines, with or without a frame</li>
    <li><b>Automaton:</b> circles, arrows, a double circle for a final state, an arrow from outside for the start</li>
    <li><b>A box</b> around a key sentence frames it, <b>scribbling over</b> deletes, <b>pencil</b> and <b>highlighter</b> stay out of the LaTeX</li>
  </ul></div>`;
const PDF_PAGE = `<div class="hint"><p><b>A page to write on.</b> What you write here stays handwriting and does not go into the LaTeX.</p>
  <p>To include it after all: menu <b>⋮</b> → “Include the handwriting in the LaTeX”.</p></div>`;

// ------------------------------------------------------------------ the notebook view
function newPage(over = {}) {
  const st = S.nb.settings;
  return { id: newPageId(), format: st.format || 'a4', paper: ink.paperId(st.paper), strokes: [], results: {}, overrides: {}, unitTypes: [], ...over };
}
async function openNotebook(slug) {
  if (S.opening === slug) return S.openPromise;
  S.opening = slug;
  S.openPromise = openNotebook1(slug).finally(() => { if (S.opening === slug) S.opening = null; });
  return S.openPromise;
}
async function openNotebook1(slug) {
  if (dirty() && S.slug && S.slug !== slug) await save();
  let nb;
  try {
    nb = await api('GET', `/api/notebooks/${slug}`);
  } catch {
    toast('Notebook not found');
    location.hash = '#/';
    return;
  }
  S.slug = slug;
  S.rev = nb.rev;
  delete nb.slug;
  delete nb.rev;
  // a notebook that does not say what language its notes are in gets one now, and keeps it
  const noLang = !nb.settings?.lang;
  nb.settings = { ...defaultSettings(), ...(nb.settings || {}) };
  if (noLang) nb.settings.lang = defaultLang();
  nb.settings.paper = ink.paperId(nb.settings.paper); // older notebooks have German paper ids
  if (!nb.pages?.length) nb.pages = [{ id: newPageId(), format: nb.settings.format, paper: nb.settings.paper, strokes: [] }];
  for (const pg of nb.pages) normalizePage(pg, nb.settings);
  if (!nb.nextId) nb.nextId = nextStrokeId(nb.pages);
  S.nb = nb;
  S.base = baseOf(nb);
  S.pageCache.clear();
  S.unitInfo.clear();
  S.dirtyPages.clear();
  S.metaDirty = false;
  S.pdfFor = null;
  S.sel = S.selPage = null;
  S.cur = nb.pages[0];
  showView('book');
  $('#title').textContent = nb.title;
  $('#title').contentEditable = S.readOnly ? 'false' : 'plaintext-only';
  document.title = `${nb.title} – Paigares`;
  applySettings();
  sheet.setPages(nb.pages, false);
  editor.close();
  setSaveState('');
  closePopovers();
  refresh();
  renderThumbs(true);
  if (noLang) changed(null);
  if (S.jump) {
    const j = S.jump;
    S.jump = null;
    requestAnimationFrame(() => jumpTo(j.pageId, j.bb));
  }
}
function normalizePage(pg, settings) {
  pg.results ||= {};
  pg.overrides ||= {};
  if (!Array.isArray(pg.unitTypes)) pg.unitTypes = [];
  if (!Array.isArray(pg.strokes)) pg.strokes = [];
  pg.format ||= 'endless'; // pages from before there was a choice grew with the writing
  pg.paper = ink.paperId(pg.paper, settings.paper);
  return pg;
}
// a page as saved: without the boxes and the bookkeeping the app adds
const plainPage = pg => JSON.parse(JSON.stringify(pg, (k, v) => (k === 'box' || k.startsWith('_') ? undefined : v)));
// the notebook as the server has it, to tell what changed here since
const baseOf = nb => ({ title: nb.title, settings: structuredClone(nb.settings), order: nb.pages.map(p => p.id), pages: new Map(nb.pages.map(p => [p.id, plainPage(p)])) });

// Another window or device saved the notebook: take its version and put the changes made here on top.
async function rebase(slug) {
  const theirs = await api('GET', `/api/notebooks/${slug}`);
  if (slug !== S.slug) return;
  theirs.settings = { ...defaultSettings(), ...(theirs.settings || {}), lang: theirs.settings?.lang || S.nb.settings.lang };
  theirs.pages = (theirs.pages || []).map(pg => normalizePage(pg, theirs.settings));
  const mine = { title: S.nb.title, settings: S.nb.settings, order: S.nb.pages.map(p => p.id), pages: new Map() };
  for (const [id] of S.dirtyPages) {
    const pg = S.nb.pages.find(p => p.id === id);
    if (pg) mine.pages.set(id, plainPage(pg));
  }
  const m = mergeNotebook(S.base, mine, theirs);
  if (!m.pages.length) m.pages.push(newPage());
  const have = new Map(S.nb.pages.map(p => [p.id, p]));
  const swapped = [];
  const pages = m.pages.map(p => {
    const old = have.get(p.id);
    if (old && canon(plainPage(old)) === canon(p)) return old;
    const pg = normalizePage(structuredClone(p), m.settings);
    if (old) { pg._v = (old._v || 0) + 1; pg._ver = (old._ver || 0) + 1; swapped.push(pg); }
    return pg;
  });
  S.rev = theirs.rev;
  S.base = baseOf(theirs);
  S.nb.title = m.title;
  S.nb.settings = { ...defaultSettings(), ...m.settings };
  S.nb.pages = pages;
  S.dirtyPages.clear();
  for (const id of m.changed) { const pg = pages.find(p => p.id === id); if (pg) S.dirtyPages.set(id, (pg._v ||= 0)); }
  S.metaDirty = m.metaChanged;
  for (const pg of swapped) { S.pageCache.delete(pg.id); thumbsStale(pg); }
  if (!pages.includes(S.cur)) S.cur = pages.find(p => p.id === S.cur?.id) || pages[0];
  if (S.selPage && !pages.includes(S.selPage)) S.sel = S.selPage = null;
  $('#title').textContent = m.title;
  document.title = `${m.title} – Paigares`;
  applySettings();
  sheet.setPages(pages, true);
  for (const pg of swapped) sheet.pageChanged(pg);
  refresh();
  renderThumbs(true);
  setSaveState(dirty() ? '…' : 'Saved');
}

// Changes from other devices (through the sync server) or windows show up while the notebook is open.
setInterval(async () => {
  if (!S.nb || document.hidden || S.saving || S.penDown || S.opening || sheet.sel || editor.unit) return;
  const slug = S.slug;
  let r;
  try { r = await api('GET', `/api/notebooks/${slug}/rev`); } catch { return; }
  if (slug !== S.slug || r.rev === S.rev || S.saving) return;
  if (dirty()) return save(); // the server says conflict, and save merges
  S.saving = true;
  try { await rebase(slug); } catch { /* the next round tries again */ } finally { S.saving = false; }
  if (dirty()) save();
}, 4000);

function jumpTo(pageId, bb) {
  if (!S.nb.pages.some(p => p.id === pageId)) return;
  sheet.scrollToBox(pageId, bb || null, !!bb);
}
function addPage(at = pageIx(curPage()) + 1, over = {}) {
  const pg = newPage(over);
  S.nb.pages.splice(at, 0, pg);
  changed(pg, true);
  changed(null);
  sheet.setPages(S.nb.pages);
  sheet.scrollToPage(at);
  renderThumbs();
  return pg;
}
function duplicatePage() {
  const src = curPage(), at = pageIx(src) + 1;
  const copy = JSON.parse(JSON.stringify(src, (k, v) => (k === 'box' || k.startsWith('_') ? undefined : v)));
  copy.id = newPageId();
  copy.strokes = copy.strokes.map(st => ({ ...st, id: sheet.cb.nextId() }));
  copy.results = {};
  S.nb.pages.splice(at, 0, copy);
  changed(copy, true);
  changed(null);
  sheet.setPages(S.nb.pages);
  sheet.scrollToPage(at);
  renderThumbs();
}
function deletePage(pg = curPage()) {
  if (S.nb.pages.length <= 1) return toast('The last page cannot be deleted.');
  if ((pg.strokes.length || pg.bg) && !confirm('Delete this page and everything on it?')) return;
  const ix = pageIx(pg);
  S.nb.pages.splice(ix, 1);
  S.dirtyPages.delete(pg.id);
  if (S.cur === pg) S.cur = S.nb.pages[Math.max(0, ix - 1)];
  if (S.selPage === pg) select(null, null, null);
  changed(null);
  sheet.setPages(S.nb.pages);
  sheet.scrollToPage(Math.max(0, ix - 1));
  renderThumbs();
}
function updatePageBar() {
  if (!S.nb) return;
  const ix = pageIx(curPage());
  $('#pglabel').textContent = $('#m-pglabel').textContent = `${ix + 1} / ${S.nb.pages.length}`;
  $('#pgprev').disabled = $('#m-prev').disabled = ix <= 0;
  $('#pgnext').disabled = $('#m-next').disabled = ix >= S.nb.pages.length - 1;
}

$('#title').addEventListener('input', () => {
  S.nb.title = $('#title').textContent.trim() || 'Notes';
  document.title = `${S.nb.title} – Paigares`;
  changed(null);
});
$('#title').addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); e.target.blur(); } });
$('#back').addEventListener('click', () => (location.hash = '#/'));
for (const id of ['#pgprev', '#m-prev']) $(id).addEventListener('click', () => sheet.scrollToPage(pageIx(curPage()) - 1));
for (const id of ['#pgnext', '#m-next']) $(id).addEventListener('click', () => sheet.scrollToPage(pageIx(curPage()) + 1));
$('#undo').addEventListener('click', () => sheet.undo());
$('#redo').addEventListener('click', () => sheet.redo());

// ------------------------------------------------------------------ tools and their options
for (const b of $$('[data-tool]')) b.addEventListener('click', () => (prefs.tool === b.dataset.tool && b.dataset.tool !== 'lasso' ? openBrushPop(b) : setTool(b.dataset.tool)));
function setTool(t) {
  prefs.tool = t;
  savePrefs();
  sheet.setTool(t);
  for (const b of $$('[data-tool]')) b.classList.toggle('on', b.dataset.tool === t);
  for (const b of $$('[data-tool-menu]')) b.classList.toggle('on', b.dataset.toolMenu === t);
  renderBrushbar();
  $('#brushpop').hidden = true;
}
function applyBrushes() {
  for (const t of ['pen', 'pencil', 'marker']) sheet.setBrush(t, prefs.brush[t]);
  sheet.eraserMode = prefs.eraser.mode;
  sheet.eraserSize = prefs.eraser.size;
}
const brushTool = () => (prefs.tool === 'pencil' || prefs.tool === 'marker' ? prefs.tool : 'pen');
function swatches(tool, list, cls = 'sw') {
  const b = prefs.brush[tool];
  return list.map(c => `<button class="${cls}${(b.color || null) === c.hex ? ' on' : ''}" data-color="${c.hex || ''}" title="${c.name}" style="--c:${c.hex || 'var(--ink)'}"></button>`).join('');
}
function widthsHtml(tool) {
  const b = prefs.brush[tool], kind = tool === 'pen' && b.type === 'ball' ? 'ball' : tool;
  const ws = ink.WIDTHS[kind], def = ink.TOOLS[kind].width;
  const cur = b.width ?? def;
  const names = ['Fine', 'Medium', 'Thick'];
  return ws.map((w, i) => `<button class="wd${Math.abs(cur - w) < 0.01 || (b.width == null && i === 1) ? ' on' : ''}" data-width="${w}" title="${names[i]}"><i style="height:${tool === 'marker' ? 4 + i * 3 : 1.5 + i * 1.6}px"></i></button>`).join('');
}
// The bar shows the active tool's colour and width as two buttons; both open everything about the
// tool (all colours, a custom one, widths, pen type). The eraser shows its mode.
function renderBrushbar() {
  const t = prefs.tool, el = $('#brushbar');
  if (t === 'eraser') {
    const e = prefs.eraser;
    el.innerHTML = `<button class="state mode" data-pop title="Eraser: whole strokes or precisely">${e.mode === 'precise' ? 'Precise' : 'Whole strokes'}</button>`;
    return;
  }
  if (t === 'lasso') {
    el.innerHTML = '<span class="hint">Circle · drag · scale by the corners · Ctrl+C/V</span>';
    return;
  }
  const tool = brushTool(), b = prefs.brush[tool];
  const kind = tool === 'pen' && b.type === 'ball' ? 'ball' : tool;
  const ws = ink.WIDTHS[kind], w = b.width ?? ink.TOOLS[kind].width;
  const i = Math.max(0, ws.findIndex(x => Math.abs(x - w) < 0.01));
  const color = b.color || (tool === 'pencil' ? '#8b8f96' : 'var(--ink)');
  const names = ['fine', 'medium', 'thick'];
  el.innerHTML = tool === 'pencil'
    ? `<button class="state width" data-pop title="Width: ${names[i] || 'own'}" aria-label="Pencil width"><i style="height:${1.5 + i * 1.6}px"></i></button>`
    : `<button class="state color" data-pop style="--c:${color}" title="Color, width${tool === 'pen' ? ', pen type' : ''}" aria-label="Color and width"></button>`;
}
// short: the top bar has little room, the popover has more
function typesHtml(b, short = false) {
  return `<button class="opt${b.type !== 'ball' ? ' on' : ''}" data-type="pen" title="Fountain pen: the line follows the pressure">${short ? 'Fountain' : 'Fountain pen'}</button><button class="opt${b.type === 'ball' ? ' on' : ''}" data-type="ball" title="Ballpoint: an even line">Ballpoint</button>`;
}
// a button of the brush bar or the brush popover; false if it was none of them
function brushAction(b) {
  const tool = brushTool();
  if (b.dataset.emode) prefs.eraser.mode = b.dataset.emode;
  else if (b.dataset.esize) prefs.eraser.size = +b.dataset.esize;
  else if ('color' in b.dataset) prefs.brush[tool].color = b.dataset.color || null;
  else if (b.dataset.width) prefs.brush[tool].width = +b.dataset.width;
  else if (b.dataset.type) {
    const br = prefs.brush.pen;
    if (br.width != null) { // keep the same fine/medium/thick choice when switching the pen type
      const i = ink.WIDTHS.pen.indexOf(br.width);
      br.width = i >= 0 ? ink.WIDTHS[b.dataset.type === 'ball' ? 'ball' : 'pen'][i] : br.width;
    }
    br.type = b.dataset.type;
  } else return false;
  savePrefs();
  applyBrushes();
  renderBrushbar();
  return true;
}
$('#brushbar').addEventListener('click', e => {
  const b = e.target.closest('button');
  if (b && 'pop' in b.dataset) { e.stopPropagation(); openBrushPop(b); }
});
// everything about the active pen in one place: all colors, a custom color, width, pen type
function brushPopHtml(tool) {
  if (prefs.tool === 'eraser') {
    const e = prefs.eraser;
    return `<div class="prow"><button class="opt${e.mode === 'stroke' ? ' on' : ''}" data-emode="stroke">Whole strokes</button><button class="opt${e.mode === 'precise' ? ' on' : ''}" data-emode="precise">Precisely</button></div>`
      + (e.mode === 'precise' ? `<div class="prow"><span>Size</span>${[8, 14, 28].map((s, i) => `<button class="wd${e.size === s ? ' on' : ''}" data-esize="${s}" title="${['Small', 'Medium', 'Large'][i]}"><i style="height:${3 + i * 3}px;width:${3 + i * 3}px;border-radius:50%"></i></button>`).join('')}</div>` : '');
  }
  const b = prefs.brush[tool];
  let h = '';
  if (tool !== 'pencil') {
    const list = tool === 'marker' ? ink.MARKER_COLORS : [...ink.COLORS, ...prefs.customColors.map(h => ({ hex: h, name: h }))];
    h += `<div class="grid">${swatches(tool, list)}</div>`;
  }
  h += `<div class="prow"><span>Width</span>${widthsHtml(tool)}</div>`;
  if (tool === 'pen') h += `<div class="prow"><span>Type</span>${typesHtml(b)}</div>`;
  if (tool !== 'pencil') h += `<label>Custom color <input type="color" id="customColor" aria-label="Custom color" value="${b.color || (tool === 'marker' ? ink.MARKER_COLORS[0].hex : '#1d2433')}"></label>`;
  return h;
}
function openBrushPop(anchor) {
  const tool = ['pen', 'marker', 'pencil', 'eraser'].includes(prefs.tool) ? brushTool() : null;
  const pop = $('#brushpop');
  if (!tool || !pop.hidden) { pop.hidden = true; return; }
  closePopovers();
  pop.innerHTML = brushPopHtml(tool);
  pop.hidden = false;
  const r = anchor.getBoundingClientRect(), br = $('#book').getBoundingClientRect();
  pop.style.left = Math.max(8, Math.min(r.left - br.left, br.width - pop.offsetWidth - 8)) + 'px';
  pop.style.right = 'auto';
}
$('#brushpop').addEventListener('click', e => {
  const b = e.target.closest('button');
  if (!b || !brushAction(b)) return;
  if ('color' in b.dataset) $('#brushpop').hidden = true;
  else $('#brushpop').innerHTML = brushPopHtml(brushTool());
});
$('#brushpop').addEventListener('change', e => {
  if (e.target.id !== 'customColor') return;
  const hex = e.target.value, tool = prefs.tool === 'marker' ? 'marker' : 'pen';
  prefs.brush[tool].color = hex;
  if (tool === 'pen' && !ink.COLORS.some(c => c.hex === hex)) prefs.customColors = [hex, ...prefs.customColors.filter(c => c !== hex)].slice(0, 6);
  savePrefs();
  applyBrushes();
  renderBrushbar();
});

// ------------------------------------------------------------------ side panel: preview, LaTeX, PDF
for (const b of $$('.tabs [data-tab]')) b.addEventListener('click', () => setTab(b.dataset.tab));
function setTab(t) {
  S.tab = t;
  document.body.classList.toggle('offpreview', t !== 'preview');
  showSideState();
  for (const b of $$('.tabs [data-tab]')) b.classList.toggle('on', b.dataset.tab === t);
  for (const d of $$('.tab')) d.hidden = d.dataset.tab !== t;
  if (t !== 'preview') editor.close();
  if (t === 'tex') showTex();
  if (t === 'pdf' && S.pdfFor !== S.doc?.tex && S.pdfKind !== 'ink') makePdf();
}
function showTex() {
  const tex = S.doc?.tex || '';
  $('#texsrc').innerHTML = esc(tex)
    .replace(/(^|[^\\])(%[^\n]*)/g, '$1<span class="c">$2</span>')
    .replace(/(\\[A-Za-z]+\*?)/g, '<span class="k">$1</span>')
    .replace(/(\$[^$\n]+\$)/g, '<span class="m">$1</span>');
}
$('#copyTex').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(S.doc.tex);
    toast('LaTeX copied to the clipboard');
  } catch {
    toast('Could not copy. Select the text in the “LaTeX” tab and copy it from there.');
  }
});
$('#openDir').addEventListener('click', async () => {
  await save();
  const r = await api('POST', `/api/notebooks/${S.slug}/open`, {}).catch(e => toast(e.message));
  if (r) toast('Folder: ' + r.path);
});
$('#makePdf').addEventListener('click', makePdf);
async function makePdf() {
  if (!S.nb) return;
  const tex = S.doc.tex;
  S.pdfKind = 'latex';
  $('#pdfstate').textContent = S.nb.settings.pixel ? 'Running LuaLaTeX (pixel font)…' : 'Running LaTeX…';
  $('#makePdf').disabled = true;
  $('#pdflog').hidden = true;
  try {
    await save();
    const r = await api('POST', `/api/notebooks/${S.slug}/pdf`, { tex });
    S.pdfFor = tex;
    $('#pdfstate').textContent = `LaTeX PDF ready (${r.engine})`;
    showPdf(`/api/notebooks/${S.slug}/pdf?t=${Date.now()}`, `${S.slug}.pdf`);
  } catch (e) {
    $('#pdfstate').textContent = 'LaTeX error';
    $('#pdflog').hidden = false;
    $('#pdflog').textContent = e.data?.log || e.message;
    $('#pdfview').hidden = true;
  } finally {
    $('#makePdf').disabled = false;
  }
}
// The PDF is drawn with pdf.js: app windows (WebKitGTK, Android) show no PDF in a frame.
function showPdf(url, name) {
  if (S.blobUrl && S.blobUrl !== url) { URL.revokeObjectURL(S.blobUrl); S.blobUrl = null; }
  S.pdfShown = { url, name };
  const a = $('#pdfDownload');
  a.href = url;
  a.download = name;
  a.hidden = false;
  return drawPdf();
}
async function drawPdf() {
  const box = $('#pdfview'), shown = S.pdfShown;
  if (!shown) return;
  const token = (S.pdfToken = (S.pdfToken || 0) + 1);
  box.hidden = false;
  const { openPdf, closePdf } = await import('./pdf.js');
  let doc;
  try { doc = await openPdf(shown.url); } catch (e) { box.textContent = 'The PDF cannot be shown here: ' + e.message; return; }
  try {
    const dpr = window.devicePixelRatio || 1, css = Math.max(200, box.clientWidth - 28);
    S.pdfWidth = box.clientWidth;
    for (let i = 1; i <= doc.numPages; i++) {
      const page = await doc.getPage(i);
      if (token !== S.pdfToken) return;
      const vp1 = page.getViewport({ scale: 1 }), vp = page.getViewport({ scale: css * dpr / vp1.width });
      const cv = Object.assign(document.createElement('canvas'), { width: Math.round(vp.width), height: Math.round(vp.height) });
      cv.style.width = css + 'px';
      await page.render({ canvasContext: cv.getContext('2d', { alpha: false }), canvas: cv, viewport: vp, background: '#ffffff' }).promise;
      if (token !== S.pdfToken) return;
      if (i === 1) box.replaceChildren(cv); else box.append(cv);
    }
  } finally { closePdf(doc); }
}
// wider or narrower side panel: draw the PDF again for the new width
new ResizeObserver(debounce(() => {
  const box = $('#pdfview');
  if (S.pdfShown && !box.hidden && box.clientWidth && Math.abs(box.clientWidth - (S.pdfWidth || 0)) > 40) drawPdf();
}, 300)).observe($('#pdfview'));
// In the app the PDF opens outside it (a PDF viewer, the browser), where it can be saved.
$('#pdfDownload').addEventListener('click', e => {
  const href = $('#pdfDownload').getAttribute('href') || '';
  if (!ENV.app || href.startsWith('blob:')) return;
  e.preventDefault();
  openOutside(href);
});
function loadScript(src) {
  return new Promise((ok, fail) => {
    if (document.querySelector(`script[src="${src}"]`)) return ok();
    const s = Object.assign(document.createElement('script'), { src, onload: ok, onerror: fail });
    document.head.append(s);
  });
}
// the pages as written, as a printable A4 PDF (imported PDF pages included)
async function makeInkPdf() {
  if (!S.nb) return;
  closePopovers();
  if (!prefs.showPreview) togglePreview(true);
  S.pdfKind = 'ink';
  setTab('pdf');
  $('#pdfstate').textContent = 'Making the handwriting PDF…';
  $('#pdflog').hidden = true;
  $('#makeInkPdf').disabled = true;
  try {
    await loadScript('vendor/pdf-lib/pdf-lib.min.js');
    const { inkPdf } = await import('./inkpdf.js');
    const bytes = await inkPdf(window.PDFLib, S.nb.pages, {
      paper: true, title: S.nb.title, author: S.nb.settings.author || '',
      loadFile: name => fetch(fileUrl(name)).then(r => { if (!r.ok) throw new Error(r.status); return r.arrayBuffer(); }),
      // a PDF page that cannot be copied as vectors (encrypted, broken) goes in as a picture, ~200 dpi
      renderBg: async bg => {
        const { renderPage } = await import('./pdf.js');
        const px = Math.min(2400, Math.max(800, Math.round((bg.w || 595) / 72 * 200)));
        const cv = await renderPage(fileUrl(bg.file), bg.page, px);
        const blob = await new Promise(ok => cv.toBlob(ok, 'image/jpeg', 0.88));
        return { bytes: new Uint8Array(await blob.arrayBuffer()), type: 'jpg' };
      },
    });
    const fb = bytes.fallbacks || [];
    const r = S.readOnly ? null : await api('POST', `/api/notebooks/${S.slug}/export`, bytes, true).catch(() => null);
    // saved on the server: downloads and the app take it from there; otherwise from memory
    const url = r ? `/api/notebooks/${S.slug}/export?t=${Date.now()}` : URL.createObjectURL(new Blob([bytes], { type: 'application/pdf' }));
    if (!r) S.blobUrl = url;
    showPdf(url, `${S.slug}-handwriting.pdf`);
    $('#pdfstate').textContent = (r ? `Handwriting PDF ready, ${plural(S.nb.pages.length, 'page', 'pages')}, also saved in the folder` : 'Handwriting PDF ready') + fallbackNote(fb);
  } catch (e) {
    $('#pdfstate').textContent = 'Handwriting PDF failed: ' + e.message;
  } finally {
    $('#makeInkPdf').disabled = false;
  }
}
$('#makeInkPdf').addEventListener('click', makeInkPdf);
// pages whose PDF background could not be copied as vectors, in a few words
function fallbackNote(fb) {
  if (!fb.length) return '';
  const pics = fb.filter(f => f.image).length, bare = fb.length - pics;
  const why = fb.some(f => f.reason === 'encrypted') ? 'PDF encrypted' : 'PDF unreadable';
  const parts = [];
  if (pics) parts.push(`${plural(pics, 'PDF page', 'PDF pages')} as images`);
  if (bare) parts.push(`${bare} without a background`);
  for (const f of fb) console.warn('Handwriting PDF:', f.file, 'page', f.page, f.reason, f.detail);
  return ` (${parts.join(', ')}: ${why})`;
}

// split view, preview on/off, full screen
function togglePreview(on = !prefs.showPreview) {
  prefs.showPreview = on;
  savePrefs();
  document.body.classList.toggle('nopreview', !on);
  showSideState();
  sheet.resize();
}
// the menu says what the side with the LaTeX shows, and offers to hide or show it
function showSideState() {
  $('#m-preview span').textContent = prefs.showPreview ? 'Hide the LaTeX side' : 'Show the LaTeX side';
  for (const b of $$('[data-show]')) {
    const on = prefs.showPreview && S.tab === b.dataset.show;
    b.classList.toggle('on', on);
    b.setAttribute('aria-checked', on);
  }
}
$('#fullBtn').addEventListener('click', () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()).catch(() => {}));
{
  const dv = $('#divider');
  let drag = null;
  dv.addEventListener('pointerdown', e => { drag = e.pointerId; dv.setPointerCapture(e.pointerId); document.body.classList.add('dragging'); });
  dv.addEventListener('pointermove', e => {
    if (drag !== e.pointerId) return;
    const r = $('.split').getBoundingClientRect();
    const vertical = getComputedStyle($('.split')).flexDirection === 'column';
    prefs.split = Math.min(0.85, Math.max(0.25, vertical ? (e.clientY - r.top) / r.height : (e.clientX - r.left) / r.width));
    applySplit();
  });
  dv.addEventListener('pointerup', () => { drag = null; savePrefs(); document.body.classList.remove('dragging'); });
}
function applySplit() {
  $('.split').style.setProperty('--split', prefs.split);
  sheet.resize();
}

// ------------------------------------------------------------------ theme
const darkQuery = matchMedia('(prefers-color-scheme: dark)');
function applyTheme() {
  const t = prefs.theme === 'system' ? (darkQuery.matches ? 'dark' : 'light') : prefs.theme;
  document.documentElement.dataset.theme = t;
  sheet.setDark(t === 'dark');
  thumbsStale();
}
darkQuery.addEventListener('change', () => prefs.theme === 'system' && applyTheme());


// ------------------------------------------------------------------ the page overview
const thumbVer = new Map(); // page id -> version drawn
function thumbsStale(pg) { if (pg) thumbVer.delete(pg.id); else thumbVer.clear(); if (prefs.drawer) renderThumbsSoon(); }
const renderThumbsSoon = debounce(() => renderThumbs(), 700);
function toggleDrawer(on = !prefs.drawer) {
  prefs.drawer = on;
  savePrefs();
  $('#drawer').hidden = !on;
  $('#drawerBtn').classList.toggle('on', on);
  sheet.resize();
  if (on) renderThumbs(true);
}
$('#drawerBtn').addEventListener('click', () => toggleDrawer());
function markThumb() {
  if (!prefs.drawer) return;
  const id = curPage()?.id;
  for (const t of $$('.pthumb')) {
    const on = t.dataset.id === id;
    if (on && !t.classList.contains('on')) t.scrollIntoView({ block: 'nearest' });
    t.classList.toggle('on', on);
  }
}
function renderThumbs(full = false) {
  if (!prefs.drawer || !S.nb) return;
  const box = $('#thumbs');
  const ids = S.nb.pages.map(p => p.id).join(',');
  if (full || box.dataset.ids !== ids) {
    box.innerHTML = S.nb.pages.map((p, i) => `<button class="pthumb" data-id="${p.id}"><canvas></canvas><span class="n">${i + 1}</span></button>`).join('');
    box.dataset.ids = ids;
    thumbVer.clear();
  }
  const dark = document.documentElement.dataset.theme === 'dark';
  const todo = S.nb.pages.filter(p => thumbVer.get(p.id) !== (p._v || 0));
  const step = () => {
    const t0 = performance.now();
    while (todo.length && performance.now() - t0 < 12) {
      const pg = todo.shift();
      const el = box.querySelector(`[data-id="${pg.id}"] canvas`);
      if (el) drawThumb(el, pg, dark);
      thumbVer.set(pg.id, pg._v || 0);
    }
    if (todo.length) requestIdleCallback(step, { timeout: 300 });
  };
  step();
  markThumb();
}
function drawThumb(cv, pg, dark) {
  const sz = ink.pageSize(pg), W = 168 * (window.devicePixelRatio || 1), k = W / sz.w;
  const H = Math.min(sz.h * k, W * 2.4);
  cv.width = W;
  cv.height = Math.round(H);
  const c = cv.getContext('2d');
  const pageDark = dark && !pg.bg;
  c.fillStyle = pageDark ? '#23262c' : pg.bg ? '#fff' : '#fffdf8';
  c.fillRect(0, 0, cv.width, cv.height);
  const X = q => q[0] * k, Y = q => q[1] * k;
  const strokes = () => {
    for (const st of pg.strokes) if (st.tool === 'marker') ink.drawStroke(c, st, X, Y, k, pageDark);
    for (const st of pg.strokes) if (st.tool !== 'marker') ink.drawStroke(c, st, X, Y, Math.max(k, 0.25), pageDark);
  };
  if (pg.bg) {
    import('./pdf.js').then(m => m.renderPage(fileUrl(pg.bg.file), pg.bg.page, W)).then(bmp => { c.drawImage(bmp, 0, 0, cv.width, sz.h * k); strokes(); }, () => strokes());
  } else {
    ink.drawPaper(c, pg.paper, sz.w, 0, H / k, x => x * k, y => y * k, k, pageDark);
    strokes();
  }
}
// tap a page to go there, drag it to move it
{
  const box = $('#thumbs');
  let drag = null;
  box.addEventListener('pointerdown', e => {
    const t = e.target.closest('.pthumb');
    if (!t) return;
    drag = { el: t, id: t.dataset.id, y0: e.clientY, moving: false, pid: e.pointerId };
  });
  box.addEventListener('pointermove', e => {
    if (!drag || e.pointerId !== drag.pid) return;
    if (!drag.moving && Math.abs(e.clientY - drag.y0) > 8) {
      drag.moving = true;
      drag.el.classList.add('dragging');
      box.setPointerCapture(e.pointerId);
    }
    if (!drag.moving) return;
    for (const t of $$('.pthumb')) t.classList.remove('drop-before', 'drop-after');
    const over = document.elementFromPoint(e.clientX, e.clientY)?.closest('.pthumb');
    if (over && over !== drag.el) {
      const r = over.getBoundingClientRect();
      drag.target = over.dataset.id;
      drag.after = e.clientY > r.top + r.height / 2;
      over.classList.add(drag.after ? 'drop-after' : 'drop-before');
    }
    const r = box.getBoundingClientRect();
    if (e.clientY < r.top + 30) box.scrollTop -= 12;
    if (e.clientY > r.bottom - 30) box.scrollTop += 12;
  });
  const end = () => {
    if (!drag) return;
    const d = drag;
    drag = null;
    for (const t of $$('.pthumb')) t.classList.remove('drop-before', 'drop-after', 'dragging');
    if (!d.moving) return sheet.scrollToPage(S.nb.pages.findIndex(p => p.id === d.id));
    if (!d.target) return;
    const pages = S.nb.pages, from = pages.findIndex(p => p.id === d.id);
    const [pg] = pages.splice(from, 1);
    let to = pages.findIndex(p => p.id === d.target) + (d.after ? 1 : 0);
    pages.splice(to, 0, pg);
    changed(null);
    sheet.setPages(pages);
    sheet.scrollToPage(to);
    renderThumbs();
  };
  box.addEventListener('pointerup', end);
  box.addEventListener('pointercancel', () => { drag = null; for (const t of $$('.pthumb')) t.classList.remove('drop-before', 'drop-after', 'dragging'); });
}
$('#drawerAdd').addEventListener('click', () => addPage());
$('#drawerPdf').addEventListener('click', () => pickPdf(false));

// ------------------------------------------------------------------ PDF import
let pdfForNew = false;
function pickPdf(asNew) {
  pdfForNew = asNew;
  closePopovers();
  $('#pdfInput').value = '';
  $('#pdfInput').click();
}
$('#pdfInput').addEventListener('change', e => { const f = e.target.files[0]; if (f) importPdf(f, pdfForNew); });
async function importPdf(file, asNew) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (String.fromCharCode(...bytes.slice(0, 5)) !== '%PDF-') return toast('This is not a PDF.');
  try {
    if (asNew) {
      const title = file.name.replace(/\.pdf$/i, '') || 'PDF';
      const nb = await api('POST', '/api/notebooks', { title, notebook: { title, settings: defaultSettings(), nextId: 1, pages: [] } });
      location.hash = `#/n/${nb.slug}`;
      await openNotebook(nb.slug);
    }
    toast('Reading the PDF…', 0);
    const { name } = await api('POST', `/api/notebooks/${S.slug}/files`, bytes, true);
    const { openPdf, pageInfos, closePdf } = await import('./pdf.js');
    const doc = await openPdf(bytes.slice());
    const infos = await pageInfos(doc, (i, n) => { if (n > 3) toast(`Reading the PDF… page ${i} of ${n}`, 0); }).finally(() => closePdf(doc));
    const made = infos.map((inf, i) => newPage({ bg: { file: name, page: i + 1, w: inf.w, h: inf.h }, bgIndex: inf.lines, latex: false, paper: 'blank', format: 'a4' }));
    let at = pageIx(curPage()) + 1;
    const only = S.nb.pages.length === 1 && !S.nb.pages[0].strokes.length && !S.nb.pages[0].bg;
    if (asNew && only) { S.nb.pages.splice(0, 1); at = 0; }
    S.nb.pages.splice(at, 0, ...made);
    for (const pg of made) changed(pg, true);
    changed(null);
    sheet.setPages(S.nb.pages);
    sheet.scrollToPage(at);
    renderThumbs();
    await save();
    toast(`${plural(made.length, 'page', 'pages')} from “${file.name}” added. Just write on them.`);
  } catch (e) {
    toast('PDF import failed: ' + e.message, 6000);
  }
}
$('#importPdf').addEventListener('click', () => pickPdf(true));

// ------------------------------------------------------------------ search
function markWords(text, q) {
  const words = q.toLowerCase().split(/\s+/).filter(w => w.length > 1).map(w => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  let h = esc(text);
  if (words.length) h = h.replace(new RegExp(`(${words.join('|')})`, 'gi'), '<mark>$1</mark>');
  return h;
}
const KIND = { hand: '', pdf: 'PDF', title: 'Title' };
async function search(q, slug) {
  const p = new URLSearchParams({ q });
  if (slug) p.set('slug', slug);
  return (await api('GET', '/api/search?' + p)).hits || [];
}
const runSearch = debounce(async () => {
  const q = $('#q').value.trim(), out = $('#hits');
  if (q.length < 2) { out.innerHTML = ''; return; }
  if (dirty()) await save();
  let hits = [];
  try { hits = await search(q, S.slug); } catch (e) { out.innerHTML = `<div class="nohits">${esc(e.message)}</div>`; return; }
  S.hits = hits;
  out.innerHTML = hits.length ? hits.map((h, i) => `<button class="hit${i ? '' : ' on'}" data-i="${i}"><span class="where">${h.page != null ? 'Page ' + (h.page + 1) : 'Notebook'}${KIND[h.kind] ? `<span class="kind">${KIND[h.kind]}</span>` : ''}</span>${markWords(h.text, q)}</button>`).join('')
    : '<div class="nohits">Nothing found. The search looks through what the models have read and the text of imported PDFs.</div>';
}, 220);
function openSearch() {
  closePopovers();
  $('#searchPanel').hidden = false;
  $('#q').focus();
  $('#q').select();
}
$('#q').addEventListener('input', runSearch);
$('#q').addEventListener('keydown', e => {
  const hs = $$('#hits .hit');
  let i = hs.findIndex(h => h.classList.contains('on'));
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    i = Math.max(0, Math.min(hs.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
    hs.forEach((h, j) => h.classList.toggle('on', j === i));
    hs[i]?.scrollIntoView({ block: 'nearest' });
  } else if (e.key === 'Enter' && hs[i]) { e.preventDefault(); hs[i].click(); }
});
$('#hits').addEventListener('click', e => {
  const b = e.target.closest('.hit');
  if (!b) return;
  const h = S.hits[+b.dataset.i];
  $$('#hits .hit').forEach(x => x.classList.toggle('on', x === b));
  if (h.pageId) jumpTo(h.pageId, h.bb);
});
// on the home view: all notebooks
const runGlobalSearch = debounce(async () => {
  const q = $('#gq').value.trim(), out = $('#ghits');
  if (q.length < 2) { out.hidden = true; $('#shelf').hidden = false; return; }
  let hits = [];
  try { hits = await search(q); } catch (e) { hits = []; }
  S.ghits = hits;
  out.hidden = false;
  $('#shelf').hidden = true;
  out.innerHTML = `<h2>${hits.length ? plural(hits.length, 'result', 'results') : 'Nothing found'}</h2>` + hits.map((h, i) => `<button class="hit" data-i="${i}"><span class="where">${esc(h.notebook)}${h.page != null ? ' · Page ' + (h.page + 1) : ''}${KIND[h.kind] ? `<span class="kind">${KIND[h.kind]}</span>` : ''}</span>${markWords(h.text, q)}</button>`).join('');
}, 220);
$('#gq').addEventListener('input', runGlobalSearch);
$('#ghits').addEventListener('click', e => {
  const b = e.target.closest('.hit');
  if (!b) return;
  const h = S.ghits[+b.dataset.i];
  if (h.pageId) S.jump = { pageId: h.pageId, bb: h.bb };
  location.hash = `#/n/${h.slug}`;
});

// ------------------------------------------------------------------ settings: page, notebook, computer
function closePopovers() { for (const p of $$('.popover')) p.hidden = true; }
$('#m-pages').addEventListener('click', () => { closePopovers(); toggleDrawer(true); });
$('#m-search').addEventListener('click', e => { e.stopPropagation(); openSearch(); });
for (const b of $$('[data-tool-menu]')) b.addEventListener('click', () => { closePopovers(); setTool(b.dataset.toolMenu); });
$('#m-preview').addEventListener('click', () => { closePopovers(); togglePreview(); });
for (const b of $$('[data-show]')) b.addEventListener('click', () => { closePopovers(); togglePreview(true); setTab(b.dataset.show); showSideState(); });
$('#nbBtn').addEventListener('click', e => {
  e.stopPropagation();
  closePopovers();
  fillSettings();
  $('#nbsettings').hidden = false;
});
$('#x-latexpdf').addEventListener('click', () => { closePopovers(); togglePreview(true); setTab('pdf'); makePdf(); });
$('#x-inkpdf').addEventListener('click', () => { closePopovers(); makeInkPdf(); });
$('#settingsBtn').addEventListener('click', e => {
  e.stopPropagation();
  const p = $('#settings');
  const open = p.hidden;
  closePopovers();
  if (open) { fillSettings(); p.hidden = false; }
});
document.addEventListener('pointerdown', e => {
  if (!e.target.closest('.popover, #settingsBtn, [data-tool], .brushbar .state, .deviceBtn, #helpBtn, .cardmore, #trashBtn, #toast')) closePopovers();
});
const COVER_NAMES = ['Teal', 'Blue', 'Red', 'Amber', 'Purple', 'Green', 'Gray', 'Pink'];
function covers(el, cur, attr) {
  el.innerHTML = COVERS.map((c, i) => `<button type="button" role="radio" aria-checked="${c === cur}" aria-label="${COVER_NAMES[i]}" title="${COVER_NAMES[i]}" class="${c === cur ? 'on' : ''}" ${attr}="${c}" style="--c:${c}"></button>`).join('');
}
function fillSettings() {
  const st = S.nb.settings, pg = curPage();
  $('#pg-paper').value = ink.paperId(pg.paper);
  $('#pg-format').value = pg.format || 'a4';
  $('#pg-paper').disabled = $('#pg-format').disabled = !!pg.bg;
  $('#pg-latex').checked = inLatex(pg);
  $('#set-lang').value = st.lang;
  $('#set-table').value = st.tableStyle;
  $('#set-pixel').checked = !!st.pixel;
  $('#set-author').value = st.author || '';
  $('#set-paper').value = ink.paperId(st.paper);
  $('#set-format').value = st.format || 'a4';
  covers($('#set-color'), st.color || COVERS[0], 'data-cover');
  showSideState();
}
const onSettingsChange = e => {
  const st = S.nb.settings, pg = curPage(), id = e.target.id, v = e.target.value;
  if (id === 'pg-paper' || id === 'pg-format') {
    pg[id === 'pg-paper' ? 'paper' : 'format'] = v;
    sheet.pageChanged(pg);
    changed(pg, false);
    thumbsStale(pg);
  } else if (id === 'pg-latex') {
    if (e.target.checked) delete pg.latex; else pg.latex = false;
    changed(pg, true);
    sheet.pageChanged(pg);
  } else if (id.startsWith('set-')) {
    if (id === 'set-lang') st.lang = v;
    if (id === 'set-table') st.tableStyle = v;
    if (id === 'set-pixel') st.pixel = e.target.checked;
    if (id === 'set-paper') st.paper = v;
    if (id === 'set-format') st.format = v;
    applySettings();
    changed(null);
  }
  refresh();
};
for (const p of ['#settings', '#nbsettings']) $(p).addEventListener('change', onSettingsChange);
$('#nbsettings').addEventListener('click', e => {
  const c = e.target.closest('[data-cover]');
  if (c) { S.nb.settings.color = c.dataset.cover; covers($('#set-color'), c.dataset.cover, 'data-cover'); changed(null); }
});
$('#set-author').addEventListener('input', e => { S.nb.settings.author = e.target.value; changed(null); });
$('#pg-del').addEventListener('click', () => { closePopovers(); deletePage(); });
$('#pg-dup').addEventListener('click', () => { closePopovers(); duplicatePage(); });
$('#set-import').addEventListener('click', () => pickPdf(false));
function applySettings() {
  sheet.fingerDraws = !!prefs.fingerDraws;
  $('#preview').classList.toggle('pixel', !!S.nb?.settings?.pixel);
  mcache.clear();
}

// ------------------------------------------------------------------ status: recognition, read only
async function pollStatus() {
  try {
    S.models = await api('GET', '/api/status');
  } catch {
    S.models = null;
  }
  const ro = !!S.models?.readOnly;
  if (ro !== !!S.readOnly) {
    S.readOnly = ro;
    document.body.classList.toggle('readonly', ro);
    sheet.readOnly = ro;
    if (ro) { editor.close(); setTool('pen'); }
    $('#title').contentEditable = ro ? 'false' : 'plaintext-only';
  }
  for (const el of $$('.rochip')) el.hidden = !ro;
  showModelStatus();
  const ready = S.models && Object.values(S.models.models).every(m => m.state === 'ready');
  setTimeout(pollStatus, ready ? 15000 : 2000);
}
// The chip only shows when something needs attention or is being read: starting, missing, errors.
function showModelStatus() {
  const m = S.models;
  let cls = 'warn', text = 'Server not reachable', title = '';
  if (m) {
    const ms = Object.entries(m.models);
    const name = k => ({ text: 'Text model', math: 'Formula model', server: 'Home server' })[k] || k;
    const bad = ms.find(([, x]) => x.state === 'missing' || x.state === 'error');
    const starting = ms.some(([, x]) => x.state === 'starting' || x.state === 'stopped');
    title = ms.map(([k, x]) => `${name(k)}: ${x.state}${x.detail ? ' – ' + x.detail : ''}`).join('\n');
    if (bad) { cls = 'bad'; text = m.recognition === 'server' ? 'No recognition on the server' : bad[1].state === 'missing' ? 'No recognition' : 'Recognition error'; }
    else if (starting) { cls = 'warn pulse'; text = m.recognition === 'server' ? 'Asking the server…' : 'Models starting…'; }
    else { cls = 'ok'; text = 'Recognition ready'; }
    const busy = reader.busy;
    if (busy && cls.startsWith('ok')) { cls = 'ok pulse'; text = `Reading ${busy}…`; }
    if (m.readOnly) cls = 'ok';
  }
  for (const el of $$('.status')) {
    el.className = 'status ' + cls;
    el.textContent = text;
    el.title = title || text;
    el.hidden = cls === 'ok';
  }
}

// ------------------------------------------------------------------ settings and sync (this device)
const deviceName = () => (ENV.android ? 'Android' : /Win/.test(navigator.platform) ? 'Windows PC' : /Mac/.test(navigator.platform) ? 'Mac' : 'Linux computer');
const fmtTime = d => { if (!d) return 'never'; try { return new Date(d.replace(/([+-]\d\d)(\d\d)$/, '$1:$2')).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }); } catch { return d; } };
function placePopover(p, anchor) {
  if (!anchor || matchMedia('(max-width: 599px)').matches) return;
  const r = anchor.getBoundingClientRect();
  p.style.top = Math.round(r.bottom + 6) + 'px';
  p.style.right = Math.max(8, Math.round(innerWidth - r.right)) + 'px';
  p.style.left = 'auto';
}
async function openDevice(anchor) {
  const p = $('#device');
  if (!p.hidden) return closePopovers();
  closePopovers();
  $('#set-theme').value = prefs.theme;
  $('#set-finger').checked = !!prefs.fingerDraws;
  $('#aboutline').textContent = S.models ? `Paigares ${S.models.version}` : '';
  placePopover(p, anchor);
  p.hidden = false;
  await renderSync();
}
for (const b of $$('.deviceBtn')) b.addEventListener('click', e => { e.stopPropagation(); openDevice(b.closest('.topbar') ? $('#settingsBtn') : b); });
$('#device').addEventListener('change', e => {
  const id = e.target.id;
  if (id === 'set-theme') { prefs.theme = e.target.value; savePrefs(); applyTheme(); }
  else if (id === 'set-finger') { prefs.fingerDraws = e.target.checked; savePrefs(); applySettings(); }
  else if (e.target.name === 'place') setPlace(e.target.value);
});
async function renderSync(code = null) {
  const box = $('#syncbox');
  if (ENV.remote) {
    box.innerHTML = `<h3>This home server</h3><p class="synced">You are logged in to the pages of this home server${S.readOnly ? ', to look at the notebooks' : ''}.</p><div class="btnrow"><button id="s-logout" class="ghost">Log out</button></div>`;
    return;
  }
  let st;
  try { st = await api('GET', '/api/sync/state'); } catch { box.innerHTML = ''; return; }
  const codeHtml = code ? `<div class="code">${esc(code.code)}</div><p class="muted small">Enter it on the new device (or in a browser at this server's address) within ${code.minutes} minutes. It works once.</p>` : '';
  if (st.role === 'hub') {
    const list = await api('GET', '/api/sync/devices').catch(() => ({ devices: [], browsers: [] }));
    const ai = S.models?.recognition === 'device';
    box.innerHTML = `<h3>Home server</h3>
      <p class="synced">This is the home server. ${ai ? 'It reads handwriting for the devices, and its pages can be written on.' : 'It keeps the notebooks of all devices and shows them. To read handwriting here as well, start it with <code>--ai</code>.'}</p>
      <div class="btnrow"><button id="s-code">Pairing code</button></div>${codeHtml}
      <h3>Paired devices</h3>
      <div class="devlist">${list.devices.length ? list.devices.map(d => `<div><span class="grow">${esc(d.name)} <span class="muted">· device ${d.device} · seen ${esc(fmtTime(d.seen))}</span></span><button class="ghost small danger" data-rmdev="${d.device}">Remove</button></div>`).join('') : '<div class="muted">None yet.</div>'}</div>
      ${list.browsers.length ? `<h3>Browsers</h3><div class="devlist">${list.browsers.map(b => `<div><span class="grow">${esc(b.name)} <span class="muted">· seen ${esc(fmtTime(b.seen))}</span></span><button class="ghost small danger" data-rmbrowser="${esc(b.id)}">Remove</button></div>`).join('')}</div>` : ''}`;
    return;
  }
  if (!st.paired) {
    box.innerHTML = `<h3>Sync</h3>
      <p class="muted small">Pair this device with your home server, and its notebooks stay the same on all your devices.</p>
      <form id="pairform">
        <label>Server <input id="s-url" aria-label="Server address" placeholder="homeserver or 100.101.102.103" autocomplete="off" autocapitalize="off" required></label>
        <label>Code <input id="s-codein" aria-label="Pairing code" placeholder="XXXX-XXXX" autocomplete="one-time-code" autocapitalize="characters" required></label>
        <label>This device <input id="s-name" aria-label="Name of this device" value="${esc(deviceName())}"></label>
        <p class="err small" id="s-err" hidden></p>
        <div class="btnrow"><button>Pair</button></div>
      </form>
      <p class="muted small">The code comes from the server (<code>paigares pair</code>) or from a device that is already paired.</p>`;
    return;
  }
  const state = st.busy ? 'Syncing…' : st.error ? `<span class="err">${esc(st.error)}</span>` : `Synced with ${esc(st.server)}`;
  const place = S.models?.recognition;
  const choose = S.models?.canChooseRecognition;
  const noAi = st.serverAi === false;
  box.innerHTML = `<h3>Sync</h3>
    <p class="synced">${state}<br><span class="muted small">Last: ${esc(fmtTime(st.lastSync))} · ${plural(st.pending, 'change', 'changes')} waiting · device ${st.device}</span></p>
    <div class="btnrow"><button id="s-now" class="ghost">Sync now</button><button id="s-invite" class="ghost">Code for another device</button><span class="grow"></span><button id="s-forget" class="ghost danger">Unpair</button></div>${codeHtml}
    <h3>Handwriting</h3>
    ${choose ? `<label class="radio"><input type="radio" name="place" value="device"${place === 'device' ? ' checked' : ''}> <span>Read on this device <span class="muted small">uses its memory and processor</span></span></label>
      <label class="radio"><input type="radio" name="place" value="server"${place === 'server' ? ' checked' : ''}${noAi ? ' disabled' : ''}> <span>Read on the home server <span class="muted small">${noAi ? 'it runs no models: start it with --ai' : 'saves memory and battery here'}</span></span></label>`
      : `<p class="synced">${place === 'server' ? (noAi ? 'Nobody reads handwriting yet: start the home server with <code>--ai</code>, or install the models on a computer.' : 'The home server reads the handwriting.') : place === 'device' ? 'This device reads the handwriting.' : 'This device has no models.'}</p>`}`;
}
async function setPlace(place) {
  try { await api('POST', '/api/settings/recognition', { place }); } catch (e) { toast(e.message); }
  try { S.models = await api('GET', '/api/status'); } catch { /* next poll */ }
  showModelStatus();
  renderSync();
}
$('#syncbox').addEventListener('submit', async e => {
  e.preventDefault();
  const err = $('#s-err'), btn = e.target.querySelector('button');
  btn.disabled = true;
  err.hidden = true;
  try {
    await api('POST', '/api/sync/connect', { url: $('#s-url').value, code: $('#s-codein').value, name: $('#s-name').value });
    toast('Paired. The notebooks are syncing.');
    S.models = await api('GET', '/api/status').catch(() => S.models);
    await renderSync();
    if (!S.nb) showHome();
  } catch (x) {
    err.textContent = x.message;
    err.hidden = false;
  } finally { btn.disabled = false; }
});
$('#syncbox').addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b || b.type === 'submit' || b.closest('form')) return;
  try {
    if (b.id === 's-now') { b.disabled = true; await api('POST', '/api/sync/now').catch(x => toast(x.message)); await renderSync(); }
    else if (b.id === 's-invite' || b.id === 's-code') await renderSync(await api('POST', '/api/sync/codes'));
    else if (b.id === 's-forget') {
      if (!confirm('Stop syncing with the home server? The notebooks stay on this device.')) return;
      await api('POST', '/api/sync/forget');
      await renderSync();
    } else if (b.id === 's-logout') {
      await api('POST', '/api/web/logout');
      location.reload();
    } else if (b.dataset.rmdev) {
      if (!confirm('Remove this device? It can no longer sync until it is paired again.')) return;
      await api('DELETE', `/api/sync/devices/${b.dataset.rmdev}`);
      await renderSync();
    } else if (b.dataset.rmbrowser) {
      await api('DELETE', `/api/sync/browsers/${b.dataset.rmbrowser}`);
      await renderSync();
    }
  } catch (x) { toast(x.message); }
});

// ------------------------------------------------------------------ help
$('#helpBtn').addEventListener('click', e => {
  e.stopPropagation();
  const p = $('#help'), open = p.hidden;
  closePopovers();
  if (open) { placePopover(p, $('#helpBtn')); p.hidden = false; }
});

// ------------------------------------------------------------------ logging in (a home server's pages, from another computer)
function showLogin() {
  if (!$('#login').hidden) return;
  for (const v of $$('.view')) v.hidden = v.id !== 'login';
  $('#logincode').focus();
}
$('#loginform').addEventListener('submit', async e => {
  e.preventDefault();
  const err = $('#loginerr');
  err.hidden = true;
  try {
    await api('POST', '/api/web/login', { code: $('#logincode').value, name: `Browser on ${deviceName()}` });
    location.reload();
  } catch (x) {
    err.textContent = x.status === 403 ? 'This code is wrong or expired. Make a new one.' : x.message;
    err.hidden = false;
  }
});

// ------------------------------------------------------------------ home: the notebooks
async function showHome() {
  if (dirty()) await save();
  S.nb = null;
  S.slug = null;
  document.title = 'Paigares';
  showView('home');
  let list = [];
  try {
    list = (await api('GET', '/api/notebooks')).notebooks;
  } catch (e) {
    toast(e.message);
  }
  S.books = list;
  const el = $('#booklist');
  showTrashButton();
  if (!list.length) {
    el.innerHTML = S.readOnly ? '<div class="nobooks"><p>No notebooks yet. They appear here once a paired device has synced.</p></div>'
      : '<div class="nobooks"><p>No notebooks yet. Create one (one per lecture works well), or import the slides of a lecture as a PDF. The <b>?</b> at the top shows how to write and opens an example.</p></div>';
    return;
  }
  const fmt = d => { try { return new Date(d.replace(/([+-]\d\d)(\d\d)$/, '$1:$2')).toLocaleDateString(undefined, { dateStyle: 'medium' }); } catch { return d; } };
  el.innerHTML = list.map(n => `
    <article class="book" data-slug="${esc(n.slug)}" style="--c:${esc(n.color || COVERS[0])}">
      <div class="spine"></div>
      <h3>${esc(n.title)}</h3>
      <div class="metarow"><p class="muted meta">${plural(n.pages, 'page', 'pages')} · ${esc(fmt(n.modified))}</p>
      <button class="ghost icon cardmore" data-more="${esc(n.slug)}" title="More: PDF, delete" aria-label="More for ${esc(n.title)}"><svg><use href="#i-more"/></svg></button></div>
    </article>`).join('');
}
// ------------------------------------------------------------------ the trash: deleted notebooks, to bring back
async function showTrashButton() {
  const b = $('#trashBtn');
  if (S.readOnly || ENV.remote) { b.hidden = true; return; }
  const t = await api('GET', '/api/trash').then(r => r.trash).catch(() => []);
  S.trash = t;
  b.hidden = !t.length;
  b.textContent = `Trash (${t.length})`;
}
$('#trashBtn').addEventListener('click', e => {
  e.stopPropagation();
  const p = $('#trashpop'), open = p.hidden;
  closePopovers();
  if (!open) return;
  const day = d => { try { return new Date(d.replace(/([+-]\d\d)(\d\d)$/, '$1:$2')).toLocaleDateString(undefined, { dateStyle: 'medium' }); } catch { return ''; } };
  p.innerHTML = '<h3>Trash</h3>' + (S.trash || []).map(t => `<div class="trashrow"><span class="grow">${esc(t.title)}<span class="muted small when">${plural(t.pages, 'page', 'pages')} · deleted ${esc(day(t.deleted || ''))}</span></span><button class="ghost" data-restore="${esc(t.name)}">Restore</button><button class="ghost icon danger" data-forget="${esc(t.name)}" title="Delete forever" aria-label="Delete ${esc(t.title)} forever">✕</button></div>`).join('');
  placePopover(p, $('#trashBtn'));
  p.hidden = false;
});
$('#trashpop').addEventListener('click', async e => {
  const f = e.target.closest('[data-forget]');
  if (f) {
    e.stopPropagation();
    if (!confirm('Delete this notebook forever? It cannot be brought back.')) return;
    try { await api('DELETE', `/api/trash/${encodeURIComponent(f.dataset.forget)}`); } catch (x) { return toast(x.message); }
    f.closest('.trashrow').remove();
    await showTrashButton();
    if (!(S.trash || []).length) closePopovers();
    return;
  }
  const b = e.target.closest('[data-restore]');
  if (!b) return;
  b.disabled = true;
  try {
    const r = await api('POST', `/api/trash/${encodeURIComponent(b.dataset.restore)}/restore`);
    closePopovers();
    toast('Restored');
    await showHome();
    return r;
  } catch (x) { toast(x.message); b.disabled = false; }
});

// a card's menu: the ⋯ button, a right click, or holding a finger on it
function openCardMenu(slug, x, y) {
  const n = (S.books || []).find(b => b.slug === slug);
  if (!n) return;
  closePopovers();
  const m = $('#cardmenu');
  m.innerHTML = (n.hasPdf ? '<button class="ghost" data-act="pdf">Open the LaTeX PDF</button>' : '')
    + `<button class="ghost" data-act="open">Open</button>`
    + (S.readOnly ? '' : '<button class="ghost danger" data-act="del">Move to the trash</button>');
  m.dataset.slug = slug;
  m.style.left = Math.min(x, innerWidth - 230) + 'px';
  m.style.top = Math.min(y, innerHeight - 160) + 'px';
  m.hidden = false;
}
$('#booklist').addEventListener('click', e => {
  const more = e.target.closest('[data-more]');
  if (more) {
    e.stopPropagation();
    const r = more.getBoundingClientRect();
    return openCardMenu(more.dataset.more, r.left - 180, r.bottom + 4);
  }
  if (S.longPressed) { S.longPressed = false; return; }
  const b = e.target.closest('.book');
  if (b) location.hash = `#/n/${b.dataset.slug}`;
});
$('#booklist').addEventListener('contextmenu', e => {
  const b = e.target.closest('.book');
  if (!b) return;
  e.preventDefault();
  openCardMenu(b.dataset.slug, e.clientX, e.clientY);
});
$('#booklist').addEventListener('pointerdown', e => {
  const b = e.target.closest('.book');
  if (!b || e.pointerType === 'mouse' || e.target.closest('[data-more]')) return;
  const x = e.clientX, y = e.clientY;
  clearTimeout(S.pressTimer);
  S.pressTimer = setTimeout(() => { S.longPressed = true; openCardMenu(b.dataset.slug, x, y); }, 550);
});
for (const t of ['pointerup', 'pointercancel', 'pointermove']) $('#booklist').addEventListener(t, e => { if (t !== 'pointermove' || e.movementX ** 2 + e.movementY ** 2 > 16) clearTimeout(S.pressTimer); });
$('#cardmenu').addEventListener('click', async e => {
  const b = e.target.closest('[data-act]'), slug = $('#cardmenu').dataset.slug;
  if (!b) return;
  closePopovers();
  if (b.dataset.act === 'open') location.hash = `#/n/${slug}`;
  else if (b.dataset.act === 'pdf') openOutside(`/api/notebooks/${slug}/pdf`);
  else if (b.dataset.act === 'del') {
    let r;
    try { r = await api('DELETE', `/api/notebooks/${slug}`); } catch (x) { return toast(x.message); }
    await showHome();
    toast('Moved to the trash', 8000, r.trashed && {
      label: 'Undo',
      run: async () => {
        await api('POST', `/api/trash/${encodeURIComponent(r.trashed)}/restore`).catch(x => toast(x.message));
        showHome();
      },
    });
  }
});
let newColor = COVERS[0];
$('#new').addEventListener('click', () => {
  $('#newform').hidden = false;
  covers($('#newcolor'), newColor, 'data-newcover');
  $('#newtitle').focus();
});
$('#newcolor').addEventListener('click', e => { const c = e.target.closest('[data-newcover]'); if (c) { newColor = c.dataset.newcover; covers($('#newcolor'), newColor, 'data-newcover'); } });
$('#newcancel').addEventListener('click', () => ($('#newform').hidden = true));
$('#newform').addEventListener('submit', async e => {
  e.preventDefault();
  const title = $('#newtitle').value.trim();
  if (!title) return;
  const settings = { ...defaultSettings(), paper: $('#newpaper').value, format: $('#newformat').value, color: newColor };
  const notebook = { title, settings, nextId: 1, pages: [{ id: newPageId(), format: settings.format, paper: settings.paper, strokes: [], results: {}, overrides: {}, unitTypes: [] }] };
  const nb = await api('POST', '/api/notebooks', { title, notebook }).catch(err => toast(err.message));
  $('#newform').hidden = true;
  $('#newtitle').value = '';
  if (nb) location.hash = `#/n/${nb.slug}`;
});
$('#example').addEventListener('click', async () => {
  closePopovers();
  const ex = await fetch('example.json').then(r => r.json());
  const nb = await api('POST', '/api/notebooks', { title: ex.title, notebook: ex }).catch(err => toast(err.message));
  if (nb) location.hash = `#/n/${nb.slug}`;
});

// ------------------------------------------------------------------ routing, keys
function showView(v) {
  if (!$('#login').hidden) return; // logging in first
  $('#home').hidden = v !== 'home';
  $('#book').hidden = v !== 'book';
  if (v === 'book') requestAnimationFrame(() => sheet.resize());
}
function route() {
  const m = /^#\/n\/([a-z0-9-]+)/.exec(location.hash);
  if (m) {
    if (m[1] !== S.slug) openNotebook(m[1]);
    else if (S.jump) { const j = S.jump; S.jump = null; jumpTo(j.pageId, j.bb); }
  } else showHome();
}
window.addEventListener('hashchange', route);

document.addEventListener('keydown', e => {
  if ($('#book').hidden) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') { e.preventDefault(); $('#gq').focus(); }
    if (e.key === 'Escape') closePopovers();
    return;
  }
  if (!S.nb) return;
  const typing = e.target.closest('input, textarea, select, [contenteditable]');
  const mod = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
  if (mod && k === 'f') { e.preventDefault(); openSearch(); return; }
  if (mod && k === 's') { e.preventDefault(); save(); return; }
  if (e.key === 'Escape') {
    if ($$('.popover').some(p => !p.hidden)) closePopovers();
    else if (sheet.sel) sheet.clearSelection();
    else select(null, null, null);
    return;
  }
  if (typing) return;
  if (mod && k === 'z') { e.preventDefault(); e.shiftKey ? sheet.redo() : sheet.undo(); }
  else if (mod && k === 'y') { e.preventDefault(); sheet.redo(); }
  else if (mod && k === 'c') { if (sheet.copySelection()) { e.preventDefault(); toast('Copied', 1200); } }
  else if (mod && k === 'x') { e.preventDefault(); sheet.cutSelection(); }
  else if (mod && k === 'v') { if (sheet.paste()) e.preventDefault(); }
  else if (mod && k === 'd') { e.preventDefault(); sheet.duplicateSelection(); }
  else if (mod && (k === '+' || k === '=')) { e.preventDefault(); sheet.zoomBy(1.25); }
  else if (mod && k === '-') { e.preventDefault(); sheet.zoomBy(0.8); }
  else if (mod && k === '0') { e.preventDefault(); sheet.fitWidth(); }
  else if (mod && k === '.') { e.preventDefault(); togglePreview(); }
  else if (mod || e.altKey) return;
  else if ((e.key === 'Delete' || e.key === 'Backspace') && sheet.sel) { e.preventDefault(); sheet.deleteSelection(); }
  else if (k === 'p') setTool('pen');
  else if (k === 'm') setTool('marker');
  else if (k === 'b') setTool('pencil');
  else if (k === 'e') setTool('eraser');
  else if (k === 'l') setTool('lasso');
  else if (e.key === 'PageDown' || e.key === 'PageUp') { sheet.view.y += (e.key === 'PageDown' ? 0.85 : -0.85) * sheet.h / sheet.s; sheet.clampView(); sheet.redraw(); }
});

// ------------------------------------------------------------------ start
applyBrushes();
setTool(prefs.tool === 'eraser' || prefs.tool === 'lasso' ? 'pen' : prefs.tool);
applyTheme();
document.body.classList.toggle('nopreview', !prefs.showPreview);
showSideState();
$('#drawer').hidden = !prefs.drawer;
$('#drawerBtn').classList.toggle('on', prefs.drawer);
applySplit();
pollStatus();
route();
window.paigares = { S, sheet, reader, refresh, save, prefs }; // for debugging and tests
